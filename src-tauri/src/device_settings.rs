//! 這台電腦為每個資料庫記住的設定，存在程式資料夾的 `databases.json`。
//!
//! 目前是自動備份的設定：備份的位置換了電腦通常就不適用，所以不放進資料庫。
//! 資料庫旁邊不建立任何檔案，否則一個資料夾放了好幾個資料庫時會很雜亂。
//!
//! 以資料庫的識別碼（[`convert::database_id`]）與位置分辨是哪一個，見 [`DeviceSettings::find`]：
//! 在檔案總管搬移或改名後仍認得；複製成兩份時則各記各的。

use std::fs;
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::backup_settings::BackupSettings;
use crate::legacy_settings::Legacy;
use crate::open_file;
use crate::tndb::convert;

pub const FILE_NAME: &str = "databases.json";
/// 內容讀不懂的設定檔改成這個名稱留著，不直接蓋掉
pub const DAMAGED_FILE_NAME: &str = "databases.json.damaged";

/// 一個資料庫檔案
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Database {
    pub path: PathBuf,
    /// 識別碼。檔案不在或讀不到時是 `None`
    pub id: Option<String>,
}

impl Database {
    /// 由檔案讀出識別碼。使用中的資料庫不可呼叫，見 `convert::database_id` 的說明
    pub fn at(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
            id: convert::database_id(path),
        }
    }

    fn path_text(&self) -> String {
        self.path.to_string_lossy().into_owned()
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Entry {
    path: String,
    #[serde(default)]
    id: Option<String>,
    backup: BackupSettings,
    /// 由舊版的設定檔移來的表單欄位設定。之後都以資料庫裡的為準；還原到還沒有這項設定的
    /// 舊備份時，才再用一次
    #[serde(default, skip_serializing_if = "Option::is_none")]
    form_fields: Option<Value>,
}

#[derive(Serialize, Deserialize, Default)]
struct Saved {
    #[serde(default)]
    databases: Vec<Entry>,
}

/// 找到的設定，以及存回去時要取代哪一筆（`None` 表示另外加一筆）
struct Found {
    index: Option<usize>,
    entry: Entry,
}

pub struct DeviceSettings {
    folder: PathBuf,
}

/// 自動備份在背景執行，讀出、修改再寫回的整段用同一把鎖，不會互相蓋掉
static LOCK: Mutex<()> = Mutex::new(());

impl DeviceSettings {
    /// `folder` 是程式的設定資料夾
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
        }
    }

    /// 讀不到（例如暫時被其他程式鎖住）時回傳錯誤，不能當成沒有設定：
    /// 接著寫入就會把所有資料庫的設定都蓋掉。呼叫前要先取得 [`LOCK`]。
    fn read(&self) -> io::Result<Vec<Entry>> {
        let path = self.folder.join(FILE_NAME);
        let content = match fs::read(&path) {
            Ok(content) => content,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        match serde_json::from_slice::<Saved>(&content) {
            Ok(saved) => Ok(saved.databases),
            Err(error) => {
                eprintln!("設定檔的內容讀不懂，改名後重新開始: {}", error);
                fs::rename(&path, self.folder.join(DAMAGED_FILE_NAME))?;
                Ok(Vec::new())
            }
        }
    }

    /// 先寫到旁邊的暫存檔、確認寫入磁碟再換過去：寫到一半失敗或斷電時，原本的設定還在
    fn write(&self, databases: Vec<Entry>) -> io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        let tmp = self.folder.join(format!("{FILE_NAME}.tmp"));
        let content = serde_json::to_string_pretty(&Saved { databases })?;
        let result = fs::File::create(&tmp)
            .and_then(|mut file| {
                file.write_all(content.as_bytes())?;
                file.sync_all()
            })
            .and_then(|()| fs::rename(&tmp, self.folder.join(FILE_NAME)));
        if result.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        result
    }

    /// 找出 `database` 的設定，依序是：
    ///
    /// 1. 同一個位置的同一個資料庫。
    /// 2. 識別碼相同、位置不同：原本的檔案確定不在了，就是搬了位置，沿用同一筆；還在，或因為
    ///    外接硬碟沒接而無法確定，就當成複本，另記一筆並視為還沒有備份過。由 v1.6.x 的 `.db` 升級而來的（原檔留在旁邊），視為搬了位置。
    /// 3. 位置相同、識別碼不同：檔案換成了另一個資料庫（例如還原），沿用選擇，紀錄從頭開始。
    fn find(entries: &[Entry], database: &Database) -> Option<Found> {
        let path = database.path_text();
        let same_path = |entry: &Entry| entry.path == path;
        let update = |index: usize, id: Option<String>| Found {
            index: Some(index),
            entry: Entry {
                path: path.clone(),
                id,
                ..entries[index].clone()
            },
        };
        let Some(id) = &database.id else {
            // 檔案暫時不在，只能以位置分辨。同一個位置有好幾筆時，最後一筆是最近使用的
            let index = entries.iter().rposition(same_path)?;
            return Some(update(index, entries[index].id.clone()));
        };
        let same_id = |entry: &Entry| entry.id.as_ref() == Some(id);
        if let Some(index) = entries
            .iter()
            .position(|entry| same_path(entry) && (same_id(entry) || entry.id.is_none()))
        {
            return Some(update(index, database.id.clone()));
        }

        let others: Vec<usize> = (0..entries.len())
            .filter(|&index| same_id(&entries[index]))
            .collect();
        let still_there = |index: &usize| {
            let other = Path::new(&entries[*index].path);
            !open_file::is_same(other, &database.path)
                && !is_upgraded(other, &database.path)
                && may_be(other, database)
        };
        if let Some(&moved) = others.iter().rev().find(|index| !still_there(index)) {
            return Some(update(moved, database.id.clone()));
        }
        if let Some(&original) = others.last() {
            let original = &entries[original];
            return Some(Found {
                index: None,
                entry: Entry {
                    path,
                    backup: BackupSettings {
                        copy_of: Some(original.path.clone()),
                        ..original.backup.without_records()
                    },
                    ..original.clone()
                },
            });
        }

        let replaced = entries.iter().rfind(|entry| same_path(entry))?;
        Some(Found {
            index: None,
            entry: Entry {
                id: database.id.clone(),
                backup: replaced.backup.without_records(),
                ..replaced.clone()
            },
        })
    }

    /// 同 [`Self::find`]，還沒有記過時由資料庫旁邊的舊設定檔讀取
    fn find_or_legacy(entries: &[Entry], database: &Database) -> Option<Found> {
        Self::find(entries, database).or_else(|| {
            let legacy = Legacy::beside(&database.path)?;
            Some(Found {
                index: None,
                entry: Entry {
                    path: database.path_text(),
                    id: database.id.clone(),
                    backup: legacy.backup(database.id.as_deref())?,
                    form_fields: None,
                },
            })
        })
    }

    fn put(entries: &mut Vec<Entry>, found: Found) {
        match found.index {
            Some(index) => entries[index] = found.entry,
            None => entries.push(found.entry),
        }
    }

    /// 備份的設定與紀錄。沒有設定過時是預設值（未啟用）
    pub fn backup(&self, database: &Database) -> io::Result<BackupSettings> {
        let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        Ok(Self::find_or_legacy(&self.read()?, database)
            .map(|found| found.entry.backup)
            .unwrap_or_default())
    }

    /// 是否還有（或可能還有）另一個檔案與 `database` 的識別碼相同，也就是互為複本。
    ///
    /// 兩者的備份從內容分辨不出屬於哪一個，預設也放在同一個資料夾，清理舊備份時只能清掉
    /// 自己建立的，否則會把另一個檔案的備份逐一清掉。
    pub fn has_copy(&self, database: &Database) -> io::Result<bool> {
        let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let entries = self.read()?;
        let noted = Self::find(&entries, database).and_then(|found| found.entry.backup.copy_of);
        let others = entries
            .iter()
            .filter(|entry| entry.id.is_some() && entry.id == database.id)
            .map(|entry| entry.path.as_str());
        Ok(noted.as_deref().into_iter().chain(others).any(|other| {
            let other = Path::new(other);
            other != database.path
                && !open_file::is_same(other, &database.path)
                && !is_upgraded(other, &database.path)
                && may_be(other, database)
        }))
    }

    /// 記得的識別碼。檔案暫時不在（例如外接硬碟沒接）時，用它找到這個資料庫的備份
    pub fn known_id(&self, path: &Path) -> Option<String> {
        let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let database = Database {
            path: path.to_path_buf(),
            id: None,
        };
        Self::find(&self.read().ok()?, &database)?.entry.id
    }

    /// 讀出備份的設定、修改再寫回，回傳存入的內容
    pub fn update_backup(
        &self,
        database: &Database,
        change: impl FnOnce(&mut BackupSettings),
    ) -> io::Result<BackupSettings> {
        let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut entries = self.read()?;
        let mut found = Self::find_or_legacy(&entries, database).unwrap_or_else(|| Found {
            index: None,
            entry: Entry {
                path: database.path_text(),
                id: database.id.clone(),
                backup: BackupSettings::default(),
                form_fields: None,
            },
        });
        change(&mut found.entry.backup);
        let saved = found.entry.backup.clone();
        Self::put(&mut entries, found);
        self.write(entries)?;
        Ok(saved)
    }

    /// 資料庫由程式複製到新的位置（變更資料庫位置），之後都用新的那一份：設定跟著過去。
    /// 原位置的檔案若之後又被開啟，就是複本。
    pub fn moved(&self, from: &Database, to: &Path) -> io::Result<()> {
        let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut entries = self.read()?;
        let Some(mut found) = Self::find_or_legacy(&entries, from) else {
            return Ok(());
        };
        found.entry.path = to.to_string_lossy().into_owned();
        Self::put(&mut entries, found);
        self.write(entries)
    }

    /// 改用另一個資料庫。還沒有設定過時沿用原本那一個的選擇，否則改用之後
    /// 自動備份會不知不覺停用。
    pub fn switched(&self, from: &Database, to: &Database) -> io::Result<()> {
        let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut entries = self.read()?;
        let found = Self::find_or_legacy(&entries, to).or_else(|| {
            let original = Self::find_or_legacy(&entries, from)?.entry;
            Some(Found {
                index: None,
                entry: Entry {
                    path: to.path_text(),
                    id: to.id.clone(),
                    backup: original.backup.without_records(),
                    form_fields: None,
                },
            })
        });
        let Some(found) = found else {
            return Ok(());
        };
        Self::put(&mut entries, found);
        self.write(entries)
    }

    /// 把資料庫旁邊的舊設定檔記到這裡，回傳這個資料庫的表單欄位設定（有的話）。
    ///
    /// 同一個資料夾的其他資料庫原本共用同一份設定，也一起記下來，舊的設定檔才能清掉。
    /// 寫入後會再讀一次確認。
    pub(crate) fn take_over(
        &self,
        database: &Database,
        legacy: &Legacy,
        others: &[Database],
    ) -> io::Result<Option<Value>> {
        let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let before = self.read()?;
        let mut entries = before.clone();
        let form_fields = legacy.form_fields();
        // 舊的設定檔若沒有分開記，好幾個資料庫裡分不出紀錄是哪一個的，都視為還沒有備份過
        let unclear = !others.is_empty() && !legacy.has_separate_records();
        for database in [database].into_iter().chain(others) {
            let known = Self::find(&entries, database);
            let is_known = known.is_some();
            let found = known.or_else(|| {
                let backup = legacy.backup(database.id.as_deref());
                if backup.is_none() && form_fields.is_none() {
                    return None;
                }
                let backup = backup.unwrap_or_default();
                Some(Found {
                    index: None,
                    entry: Entry {
                        path: database.path_text(),
                        id: database.id.clone(),
                        backup: if unclear {
                            backup.without_records()
                        } else {
                            backup
                        },
                        form_fields: form_fields.clone(),
                    },
                })
            });
            let Some(mut found) = found else { continue };
            if is_known && found.entry.form_fields.is_none() {
                found.entry.form_fields = form_fields.clone();
            }
            Self::put(&mut entries, found);
        }
        if entries != before {
            self.write(entries.clone())?;
            if self.read()? != entries {
                return Err(io::Error::other("寫入的設定與讀回的不同"));
            }
        }
        Ok(Self::find(&entries, database).and_then(|found| found.entry.form_fields))
    }
}

/// `new` 是否為 `old`（v1.6.x 的 `.db`）升級後的檔案：同一個資料夾、檔名相同。
/// 升級後原檔留在旁邊，但不再使用，不算另一個資料庫。
fn is_upgraded(old: &Path, new: &Path) -> bool {
    old.parent() == new.parent()
        && old.file_stem() == new.file_stem()
        && old
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("db"))
        && convert::has_tndb_extension(new)
}

/// `path` 是不是與 `database` 識別碼相同的檔案。無法確定時視為是：弄錯的話，另一個檔案的
/// 備份會被當成舊備份清掉。
fn may_be(path: &Path, database: &Database) -> bool {
    if !path.exists() {
        // 在同一個磁碟、原本的資料夾也還在，才能確定檔案不在了。不同的磁碟可能只是沒接，
        // 或同一個代號（例如 E:）現在接的是另一個隨身碟
        let folder_is_there = path.parent().is_some_and(Path::is_dir);
        return !(folder_is_there && volume(path) == volume(&database.path));
    }
    let id = convert::database_id(path);
    id.is_none() || id == database.id
}

/// 檔案在哪一個磁碟：Windows 是磁碟代號或網路位置，其他系統是外接磁碟掛載的資料夾。
/// 內建的磁碟是空的路徑。
fn volume(path: &Path) -> PathBuf {
    if let Some(Component::Prefix(prefix)) = path.components().next() {
        return match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => {
                PathBuf::from(char::from(letter.to_ascii_uppercase()).to_string())
            }
            Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => {
                Path::new(&server.to_ascii_lowercase()).join(share.to_ascii_lowercase())
            }
            _ => PathBuf::from(prefix.as_os_str()),
        };
    }
    // 掛載的資料夾在第幾層
    let depth = [
        ("/Volumes", 3),
        ("/mnt", 3),
        ("/media", 4),
        ("/run/media", 5),
    ]
    .into_iter()
    .find(|(folder, _)| path.starts_with(folder))
    .map_or(0, |(_, depth)| depth);
    path.components().take(depth).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(unix)]
    fn volumes_are_told_apart() {
        let same = |a: &str, b: &str| volume(Path::new(a)) == volume(Path::new(b));
        assert!(same("/Users/a/x.tndb", "/Users/a/文件/x.tndb"));
        assert!(same("/Volumes/USB/x.tndb", "/Volumes/USB/舊的/x.tndb"));
        assert!(!same("/Volumes/USB/x.tndb", "/Users/a/x.tndb"));
        assert!(!same("/Volumes/USB/x.tndb", "/Volumes/備份碟/x.tndb"));
        assert!(!same("/media/a/USB/x.tndb", "/home/a/x.tndb"));
        assert!(!same("/run/media/a/USB/x.tndb", "/run/media/a/B/x.tndb"));
    }

    #[test]
    #[cfg(windows)]
    fn volumes_are_told_apart() {
        let same = |a: &str, b: &str| volume(Path::new(a)) == volume(Path::new(b));
        assert!(same(r"C:\a\x.tndb", r"c:\b\x.tndb"));
        assert!(same(r"C:\a\x.tndb", r"\\?\C:\b\x.tndb"));
        assert!(!same(r"E:\x.tndb", r"C:\x.tndb"));
        assert!(same(r"\\NAS\個案\x.tndb", r"\\nas\個案\b\x.tndb"));
        assert!(!same(r"\\nas\a\x.tndb", r"\\nas\b\x.tndb"));
    }

    #[test]
    fn a_file_on_another_volume_may_still_be_there() {
        // 資料夾還在、檔案不在，但在另一個磁碟：可能換成了另一個隨身碟
        let database = Database {
            path: PathBuf::from("/Volumes/USB/x.tndb"),
            id: Some("1".into()),
        };
        let missing = std::env::temp_dir().join("theranotes-沒有這個檔案.tndb");
        assert!(may_be(&missing, &database));
        let beside = Database {
            path: std::env::temp_dir().join("x.tndb"),
            ..database
        };
        assert!(!may_be(&missing, &beside));
    }
}
