//! 備份檔：格式、命名、列出與依份數清理。
//!
//! 備份就是資料庫檔案本身的完整複本（`.tndb`；尚未升級的 v1.6.x 資料庫則是 `.db`），
//! 附件存在資料庫裡，所以備份一定包含附件。備份以備份當時的密碼加密。
//!
//! 檔名：`TheraNotes_backup_YYYYMMDD_HHMMSS.tndb`。同一秒內有第二份時加上 `_2`、`_3`…。
//! 備份放在使用者選擇的資料夾底下的 `backups/` 子資料夾；沒有選過時放在預設的位置，
//! 每個資料庫各有一個子資料夾（[`own_folder`]）。
//!
//! 還原備份之前保留的資料放在同一個子資料夾，檔名是 `TheraNotes_before_restore_…`。
//! 它不算在保留份數內，也不會被自動清理：那是反悔還原的唯一依據，由使用者自己決定何時刪除。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::NaiveDateTime;

use crate::device_settings::Database;
use crate::open_file;
use crate::tndb::convert;

/// 備份檔名的開頭
pub const PREFIX: &str = "TheraNotes_backup_";

/// 還原前保留的資料，檔名的開頭
pub const BEFORE_RESTORE_PREFIX: &str = "TheraNotes_before_restore_";

/// 備份放在所選資料夾底下的這個子資料夾
pub const SUBDIR: &str = "backups";

/// 預設保留份數
pub const DEFAULT_KEEP_COUNT: u32 = 7;

/// 保留份數的範圍
pub const MIN_KEEP_COUNT: u32 = 1;
pub const MAX_KEEP_COUNT: u32 = 100;

const TIMESTAMP_FORMAT: &str = "%Y%m%d_%H%M%S";

/// 一份備份檔
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupFile {
    pub path: PathBuf,
    pub created: NaiveDateTime,
    /// 同一秒內的第幾份（1 起算）
    pub sequence: u32,
    pub size: u64,
}

/// 備份資料夾的概況
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Summary {
    pub count: usize,
    pub total_bytes: u64,
}

/// 把使用者設定的份數限制在允許範圍內
pub fn clamp_keep_count(keep: u32) -> u32 {
    keep.clamp(MIN_KEEP_COUNT, MAX_KEEP_COUNT)
}

/// 預設位置 `root` 底下，屬於 `database` 的資料夾：檔名加上識別碼的開頭，例如
/// `TheraNotes-3f2a9c1b`。資料庫改名之後仍用原本那一個。
///
/// 讀不到識別碼時回傳 `root` 本身，使用者可以在裡面找。
pub fn own_folder(root: &Path, database: &Database) -> PathBuf {
    let Some(id) = &database.id else {
        return root.to_path_buf();
    };
    let suffix = format!("-{}", &id[..id.len().min(8)]);
    let existing = fs::read_dir(root).ok().and_then(|entries| {
        entries
            .flatten()
            .find(|entry| entry.file_name().to_string_lossy().ends_with(&suffix))
    });
    match existing {
        Some(entry) => entry.path(),
        None => {
            let stem = database.path.file_stem().unwrap_or_default();
            root.join(format!("{}{suffix}", stem.to_string_lossy()))
        }
    }
}

/// 建立預設的備份位置。Windows 上以圓點開頭的資料夾不會自動隱藏，另外設定。
pub fn prepare_root(root: &Path) -> io::Result<()> {
    if root.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(root)?;
    #[cfg(windows)]
    if let Some(folder) = root.ancestors().find(|folder| {
        folder
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with('.'))
    }) {
        hide(folder);
    }
    Ok(())
}

/// 隱藏資料夾。沒有成功也不影響備份
#[cfg(windows)]
fn hide(folder: &Path) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{SetFileAttributesW, FILE_ATTRIBUTE_HIDDEN};

    let path: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: `path` 以 0 結尾，呼叫期間一直有效
    if unsafe { SetFileAttributesW(path.as_ptr(), FILE_ATTRIBUTE_HIDDEN) } == 0 {
        eprintln!("無法隱藏備份資料夾: {}", io::Error::last_os_error());
    }
}

/// 資料夾裡有沒有可以還原的檔案（一般備份、還原前與升級前保留的資料）
pub fn has_backups(folder: &Path) -> bool {
    fs::read_dir(folder).is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            let path = entry.path();
            let is_database = convert::has_tndb_extension(&path)
                || path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("db"));
            is_database && open_file::is_backup(&path)
        })
    })
}

/// 解析備份檔名，回傳建立時間與序號；不是備份檔時回傳 `None`
pub fn parse_name(file_name: &str) -> Option<(NaiveDateTime, u32)> {
    parse_after_prefix(file_name, PREFIX)
}

/// 檔名上的建立時間，備份與還原前保留的資料都認得
pub fn time_in_name(file_name: &str) -> Option<NaiveDateTime> {
    parse_after_prefix(file_name, PREFIX)
        .or_else(|| parse_after_prefix(file_name, BEFORE_RESTORE_PREFIX))
        .map(|(created, _)| created)
}

fn parse_after_prefix(file_name: &str, prefix: &str) -> Option<(NaiveDateTime, u32)> {
    let rest = file_name.strip_prefix(prefix)?;
    let stem = rest
        .strip_suffix(".tndb")
        .or_else(|| rest.strip_suffix(".db"))?;
    // YYYYMMDD_HHMMSS 共 15 個字元，之後可能接 _序號
    if stem.len() < 15 || !stem.is_char_boundary(15) {
        return None;
    }
    let (timestamp, suffix) = stem.split_at(15);
    let created = NaiveDateTime::parse_from_str(timestamp, TIMESTAMP_FORMAT).ok()?;
    let sequence = if suffix.is_empty() {
        1
    } else {
        let digits = suffix.strip_prefix('_')?;
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        digits.parse().ok().filter(|n| *n >= 2)?
    };
    Some((created, sequence))
}

/// 列出資料夾內的備份檔，新的在前
pub fn list(backups_dir: &Path) -> io::Result<Vec<BackupFile>> {
    let entries = match fs::read_dir(backups_dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut backups = Vec::new();
    for entry in entries {
        let entry = entry?;
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let Some((created, sequence)) = parse_name(&name) else {
            continue;
        };
        let metadata = entry.metadata()?;
        if !metadata.is_file() {
            continue;
        }
        backups.push(BackupFile {
            path: entry.path(),
            created,
            sequence,
            size: metadata.len(),
        });
    }
    backups.sort_by(|a, b| (b.created, b.sequence, &b.path).cmp(&(a.created, a.sequence, &a.path)));
    Ok(backups)
}

/// 備份份數與總大小
pub fn summary(backups_dir: &Path) -> io::Result<Summary> {
    let backups = list(backups_dir)?;
    Ok(Summary {
        count: backups.len(),
        total_bytes: backups.iter().map(|b| b.size).sum(),
    })
}

/// 只留最新的 `keep` 份，其餘刪除，回傳刪掉的檔案。`keep` 至少視為 1。
///
/// 只算與 `just_created` 同一個資料庫的備份。同一個資料夾可能放了好幾個資料庫的備份，
/// 屬於其他資料庫或無法分辨的一律留著。
///
/// 這個資料庫有複本時，兩者的備份分辨不出屬於哪一個。`own` 列出這個檔案自己建立的備份，
/// 有給的話只算、也只刪這些。
///
/// `just_created` 是剛完成的那一份，一定留下。新舊看的是檔名上的時間，電腦的時間調整過
/// （或到了較晚的時區）時，剛完成的那一份反而可能排在後面。
pub fn prune(
    backups_dir: &Path,
    keep: u32,
    just_created: &Path,
    own: Option<&[PathBuf]>,
) -> io::Result<Vec<PathBuf>> {
    let keep = clamp_keep_count(keep) as usize;
    let mut backups = list(backups_dir)?;
    if let Some(own) = own {
        backups.retain(|backup| backup.path == just_created || own.contains(&backup.path));
    }
    // 份數還不到就不必打開每一份來分辨（雲端資料夾裡的檔案一讀就會下載）
    if backups.len() <= keep {
        return Ok(Vec::new());
    }
    let Some(database) = convert::database_id(just_created) else {
        return Ok(Vec::new());
    };
    backups.retain(|backup| convert::database_id(&backup.path).as_ref() == Some(&database));
    // 穩定排序：剛完成的移到最前面，其餘維持由新到舊
    backups.sort_by_key(|backup| backup.path != just_created);
    let mut removed = Vec::new();
    for backup in backups.into_iter().skip(keep) {
        fs::remove_file(&backup.path)?;
        removed.push(backup.path);
    }
    Ok(removed)
}

/// 超過這個時間的暫存檔，視為先前中斷的備份留下的
const STALE_TMP: Duration = Duration::from_secs(60 * 60);

/// 移除中途被強制結束（例如關閉時略過備份）而留下的暫存檔。清不掉不影響備份。
fn remove_stale_tmp(backups_dir: &Path) {
    let Ok(entries) = fs::read_dir(backups_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let is_tmp = name
            .to_str()
            .and_then(|name| name.strip_suffix(".tmp"))
            .is_some_and(|name| time_in_name(name).is_some());
        let is_stale = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .is_ok_and(|modified| modified.elapsed().is_ok_and(|age| age > STALE_TMP));
        if is_tmp && is_stale {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// 為 `db` 建一份備份，放進 `backups_dir`（不存在時建立），回傳備份檔的位置。
/// 上一層資料夾必須已經存在：外接磁碟沒接時要失敗，不能在本機另建一個同名的資料夾。
///
/// 以寫暫存檔、落盤、逐位元組比對、改名的方式完成，途中失敗不會留下不完整的備份。
/// 呼叫端要確保複製期間沒有寫入資料庫；使用中的資料庫請用 [`create_while_open`]。
pub fn create(db: &Path, backups_dir: &Path, now: NaiveDateTime) -> io::Result<PathBuf> {
    let path = next_path(db, backups_dir, PREFIX, now)?;
    convert::copy_verified(db, &path)?;
    Ok(path)
}

/// 同 [`create`]，但備份期間仍可讀寫資料庫，過程中以（已完成，全部）回報進度。
pub fn create_while_open(
    db: &Path,
    backups_dir: &Path,
    now: NaiveDateTime,
    while_idle: convert::WhileIdle,
    progress: &mut dyn FnMut(u64, u64),
) -> io::Result<PathBuf> {
    let path = next_path(db, backups_dir, PREFIX, now)?;
    convert::copy_open_database(db, &path, while_idle, progress)?;
    Ok(path)
}

/// 還原前保留目前的資料庫，檔名與一般備份不同，不會被自動清理。
/// 與 [`create`] 相同，但資料庫上次沒有正常關閉、旁邊留有日誌檔時不拒絕，而是一起保留。
pub fn create_before_restore(
    db: &Path,
    backups_dir: &Path,
    now: NaiveDateTime,
) -> io::Result<PathBuf> {
    let path = next_path(db, backups_dir, BEFORE_RESTORE_PREFIX, now)?;
    convert::copy_with_pending_writes(db, &path)?;
    Ok(path)
}

/// 新備份的位置。會先建立資料夾，並清掉先前中斷的備份留下的暫存檔。
fn next_path(
    db: &Path,
    backups_dir: &Path,
    prefix: &str,
    now: NaiveDateTime,
) -> io::Result<PathBuf> {
    match fs::create_dir(backups_dir) {
        Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error),
        _ => {}
    }
    remove_stale_tmp(backups_dir);
    let extension = if convert::has_tndb_extension(db) {
        "tndb"
    } else {
        "db"
    };
    let timestamp = now.format(TIMESTAMP_FORMAT).to_string();
    let mut sequence = 1;
    loop {
        let name = if sequence == 1 {
            format!("{prefix}{timestamp}.{extension}")
        } else {
            format!("{prefix}{timestamp}_{sequence}.{extension}")
        };
        let candidate = backups_dir.join(name);
        if !candidate.exists() {
            return Ok(candidate);
        }
        sequence += 1;
    }
}
