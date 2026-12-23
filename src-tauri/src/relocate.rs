//! 把資料庫複製到新的資料夾（變更資料庫位置）。原位置的檔案不動。

use std::io;
use std::path::{Path, PathBuf};

use crate::tndb::convert;

/// 把 `database` 複製到 `folder`，沿用原本的檔名，回傳新檔案的路徑。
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
    Ok(copy)
}
