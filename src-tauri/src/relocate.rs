//! 把資料庫連同設定檔複製到新的資料夾（變更資料庫位置）。原位置的檔案不動。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::tndb::convert;

/// 把 `database` 與旁邊的設定檔複製到 `folder`，沿用原本的檔名，回傳新檔案的路徑。
///
/// 複製後會與原檔比對。任何一步失敗都不會在新位置留下資料庫，
/// 否則下次會把不完整的檔案當成那裡原有的資料庫。呼叫期間不能有人寫入資料庫。
pub fn copy_to(database: &Path, folder: &Path) -> io::Result<PathBuf> {
    let name = database
        .file_name()
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    let copy = folder.join(name);
    if copy.exists() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    convert::copy_verified(database, &copy)?;
    let settings = match database.parent() {
        Some(from) => copy_settings(&from.join("system"), &folder.join("system")),
        None => Ok(()),
    };
    if let Err(error) = settings {
        let _ = fs::remove_file(&copy);
        return Err(error);
    }
    Ok(copy)
}

/// 複製資料庫旁 system 資料夾裡的設定檔（備份、表單欄位、介面狀態）。
/// 新位置已經有同名的檔案時保留新位置的。
pub fn copy_settings(from: &Path, to: &Path) -> io::Result<()> {
    if !from.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_file() && !target.exists() {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}
