//! 跳過 .tndb 檔頭的 SQLite 讀寫層（VFS）。
//!
//! 包在作業系統預設的 VFS 外面：主資料庫檔的讀、寫、截斷、檔案大小一律位移
//! `HEADER_SIZE`；鎖定、同步、日誌檔、暫存檔原樣轉交。SQLCipher 在這一層之上
//! 運作，不知道檔頭存在。
//!
//! 檔頭的讀寫走 `sqlite3_file_control` 的自訂代碼，使用 SQLite 自己開啟的檔案
//! 代碼。原因：在 Unix 上，程式若另外開啟同一個檔再關閉，會讓該程序在這個檔
//! 上的 POSIX 鎖全部被釋放。
use super::header::{Header, HEADER_SIZE, MAGIC};
use rusqlite::{ffi, Connection};
use std::os::raw::{c_char, c_int, c_void};
use std::sync::Once;

pub const VFS_NAME: &str = "tndb";
const VFS_NAME_C: &std::ffi::CStr = c"tndb";
const OFFSET: i64 = HEADER_SIZE as i64;
pub const FCNTL_READ_HEADER: c_int = 0x544E_0001;
pub const FCNTL_WRITE_HEADER: c_int = 0x544E_0002;

#[repr(C)]
struct TnFile {
    base: ffi::sqlite3_file,
    offset: i64,
    // 之後緊接底層 VFS 的 sqlite3_file
}

const fn prefix() -> usize {
    (std::mem::size_of::<TnFile>() + 7) & !7
}

unsafe fn real(f: *mut ffi::sqlite3_file) -> *mut ffi::sqlite3_file {
    (f as *mut u8).add(prefix()) as *mut ffi::sqlite3_file
}
unsafe fn off(f: *mut ffi::sqlite3_file) -> i64 {
    (*(f as *mut TnFile)).offset
}
unsafe fn m(f: *mut ffi::sqlite3_file) -> &'static ffi::sqlite3_io_methods {
    &*(*real(f)).pMethods
}
unsafe fn orig(v: *mut ffi::sqlite3_vfs) -> *mut ffi::sqlite3_vfs {
    (*v).pAppData as *mut ffi::sqlite3_vfs
}

// ---------- sqlite3_io_methods ----------

unsafe extern "C" fn x_close(f: *mut ffi::sqlite3_file) -> c_int {
    m(f).xClose.unwrap()(real(f))
}
unsafe extern "C" fn x_read(f: *mut ffi::sqlite3_file, b: *mut c_void, n: c_int, o: i64) -> c_int {
    m(f).xRead.unwrap()(real(f), b, n, o + off(f))
}
unsafe extern "C" fn x_write(
    f: *mut ffi::sqlite3_file,
    b: *const c_void,
    n: c_int,
    o: i64,
) -> c_int {
    m(f).xWrite.unwrap()(real(f), b, n, o + off(f))
}
unsafe extern "C" fn x_truncate(f: *mut ffi::sqlite3_file, size: i64) -> c_int {
    m(f).xTruncate.unwrap()(real(f), size + off(f))
}
unsafe extern "C" fn x_sync(f: *mut ffi::sqlite3_file, flags: c_int) -> c_int {
    m(f).xSync.unwrap()(real(f), flags)
}
unsafe extern "C" fn x_file_size(f: *mut ffi::sqlite3_file, out: *mut i64) -> c_int {
    let rc = m(f).xFileSize.unwrap()(real(f), out);
    if rc == ffi::SQLITE_OK {
        *out = (*out - off(f)).max(0);
    }
    rc
}
unsafe extern "C" fn x_lock(f: *mut ffi::sqlite3_file, l: c_int) -> c_int {
    m(f).xLock.unwrap()(real(f), l)
}
unsafe extern "C" fn x_unlock(f: *mut ffi::sqlite3_file, l: c_int) -> c_int {
    m(f).xUnlock.unwrap()(real(f), l)
}
unsafe extern "C" fn x_check_reserved(f: *mut ffi::sqlite3_file, out: *mut c_int) -> c_int {
    m(f).xCheckReservedLock.unwrap()(real(f), out)
}
unsafe extern "C" fn x_file_control(
    f: *mut ffi::sqlite3_file,
    op: c_int,
    arg: *mut c_void,
) -> c_int {
    let o = off(f);
    match op {
        FCNTL_READ_HEADER if o > 0 => {
            return m(f).xRead.unwrap()(real(f), arg, HEADER_SIZE as c_int, 0);
        }
        FCNTL_WRITE_HEADER if o > 0 => {
            let rc = m(f).xWrite.unwrap()(real(f), arg, HEADER_SIZE as c_int, 0);
            if rc != ffi::SQLITE_OK {
                return rc;
            }
            return m(f).xSync.unwrap()(real(f), ffi::SQLITE_SYNC_FULL);
        }
        ffi::SQLITE_FCNTL_SIZE_HINT => {
            let mut hint = *(arg as *mut i64) + o;
            return m(f).xFileControl.unwrap()(real(f), op, &mut hint as *mut i64 as *mut c_void);
        }
        _ => {}
    }
    m(f).xFileControl.unwrap()(real(f), op, arg)
}
unsafe extern "C" fn x_sector_size(f: *mut ffi::sqlite3_file) -> c_int {
    m(f).xSectorSize.unwrap()(real(f))
}
unsafe extern "C" fn x_dev_char(f: *mut ffi::sqlite3_file) -> c_int {
    m(f).xDeviceCharacteristics.unwrap()(real(f))
}
unsafe extern "C" fn x_shm_map(
    f: *mut ffi::sqlite3_file,
    pg: c_int,
    sz: c_int,
    ext: c_int,
    pp: *mut *mut c_void,
) -> c_int {
    match (m(f).iVersion >= 2, m(f).xShmMap) {
        (true, Some(g)) => g(real(f), pg, sz, ext, pp),
        _ => ffi::SQLITE_IOERR,
    }
}
unsafe extern "C" fn x_shm_lock(f: *mut ffi::sqlite3_file, o: c_int, n: c_int, fl: c_int) -> c_int {
    match (m(f).iVersion >= 2, m(f).xShmLock) {
        (true, Some(g)) => g(real(f), o, n, fl),
        _ => ffi::SQLITE_IOERR,
    }
}
unsafe extern "C" fn x_shm_barrier(f: *mut ffi::sqlite3_file) {
    if let (true, Some(g)) = (m(f).iVersion >= 2, m(f).xShmBarrier) {
        g(real(f))
    }
}
unsafe extern "C" fn x_shm_unmap(f: *mut ffi::sqlite3_file, del: c_int) -> c_int {
    match (m(f).iVersion >= 2, m(f).xShmUnmap) {
        (true, Some(g)) => g(real(f), del),
        _ => ffi::SQLITE_OK,
    }
}

// iVersion 2：不提供 xFetch/xUnfetch，記憶體對映讀寫因此停用（對映會繞過位移）。
static IO_METHODS: ffi::sqlite3_io_methods = ffi::sqlite3_io_methods {
    iVersion: 2,
    xClose: Some(x_close),
    xRead: Some(x_read),
    xWrite: Some(x_write),
    xTruncate: Some(x_truncate),
    xSync: Some(x_sync),
    xFileSize: Some(x_file_size),
    xLock: Some(x_lock),
    xUnlock: Some(x_unlock),
    xCheckReservedLock: Some(x_check_reserved),
    xFileControl: Some(x_file_control),
    xSectorSize: Some(x_sector_size),
    xDeviceCharacteristics: Some(x_dev_char),
    xShmMap: Some(x_shm_map),
    xShmLock: Some(x_shm_lock),
    xShmBarrier: Some(x_shm_barrier),
    xShmUnmap: Some(x_shm_unmap),
    xFetch: None,
    xUnfetch: None,
};

// ---------- sqlite3_vfs ----------

unsafe extern "C" fn v_open(
    v: *mut ffi::sqlite3_vfs,
    name: *const c_char,
    f: *mut ffi::sqlite3_file,
    flags: c_int,
    out_flags: *mut c_int,
) -> c_int {
    let o = orig(v);
    let t = f as *mut TnFile;
    (*t).base.pMethods = std::ptr::null();
    (*t).offset = 0;
    let r = real(f);
    (*r).pMethods = std::ptr::null();
    let rc = (*o).xOpen.unwrap()(o, name, r, flags, out_flags);
    if rc != ffi::SQLITE_OK {
        if !(*r).pMethods.is_null() {
            (*(*r).pMethods).xClose.unwrap()(r);
        }
        return rc;
    }
    if flags & ffi::SQLITE_OPEN_MAIN_DB != 0 {
        let rc = init_main_db(r, flags);
        if rc != ffi::SQLITE_OK {
            (*(*r).pMethods).xClose.unwrap()(r);
            return rc;
        }
        (*t).offset = OFFSET;
    }
    (*t).base.pMethods = &IO_METHODS;
    ffi::SQLITE_OK
}

/// 空檔：寫入空白檔頭。既有檔：必須以識別字串開頭且長度不小於檔頭。
unsafe fn init_main_db(r: *mut ffi::sqlite3_file, flags: c_int) -> c_int {
    let io = &*(*r).pMethods;
    let mut size: i64 = 0;
    let rc = io.xFileSize.unwrap()(r, &mut size);
    if rc != ffi::SQLITE_OK {
        return rc;
    }
    if size == 0 {
        if flags & ffi::SQLITE_OPEN_READWRITE == 0 {
            return ffi::SQLITE_CANTOPEN;
        }
        let bytes = Header::new().to_bytes();
        let rc = io.xWrite.unwrap()(r, bytes.as_ptr() as *const c_void, HEADER_SIZE as c_int, 0);
        if rc != ffi::SQLITE_OK {
            return rc;
        }
        return io.xSync.unwrap()(r, ffi::SQLITE_SYNC_FULL);
    }
    if size < OFFSET {
        return ffi::SQLITE_NOTADB;
    }
    let mut head = [0u8; HEADER_SIZE];
    let rc = io.xRead.unwrap()(r, head.as_mut_ptr() as *mut c_void, HEADER_SIZE as c_int, 0);
    if rc != ffi::SQLITE_OK {
        return rc;
    }
    if &head[0..8] != MAGIC || Header::from_bytes(&head).is_err() {
        return ffi::SQLITE_NOTADB;
    }
    ffi::SQLITE_OK
}

unsafe extern "C" fn v_delete(v: *mut ffi::sqlite3_vfs, n: *const c_char, s: c_int) -> c_int {
    let o = orig(v);
    (*o).xDelete.unwrap()(o, n, s)
}
unsafe extern "C" fn v_access(
    v: *mut ffi::sqlite3_vfs,
    n: *const c_char,
    fl: c_int,
    out: *mut c_int,
) -> c_int {
    let o = orig(v);
    (*o).xAccess.unwrap()(o, n, fl, out)
}
unsafe extern "C" fn v_full_pathname(
    v: *mut ffi::sqlite3_vfs,
    n: *const c_char,
    len: c_int,
    out: *mut c_char,
) -> c_int {
    let o = orig(v);
    (*o).xFullPathname.unwrap()(o, n, len, out)
}
unsafe extern "C" fn v_randomness(v: *mut ffi::sqlite3_vfs, n: c_int, out: *mut c_char) -> c_int {
    let o = orig(v);
    (*o).xRandomness.unwrap()(o, n, out)
}
unsafe extern "C" fn v_sleep(v: *mut ffi::sqlite3_vfs, us: c_int) -> c_int {
    let o = orig(v);
    (*o).xSleep.unwrap()(o, us)
}
unsafe extern "C" fn v_current_time(v: *mut ffi::sqlite3_vfs, out: *mut f64) -> c_int {
    let o = orig(v);
    (*o).xCurrentTime.unwrap()(o, out)
}
unsafe extern "C" fn v_get_last_error(
    v: *mut ffi::sqlite3_vfs,
    n: c_int,
    out: *mut c_char,
) -> c_int {
    let o = orig(v);
    match (*o).xGetLastError {
        Some(g) => g(o, n, out),
        None => 0,
    }
}
unsafe extern "C" fn v_current_time_i64(v: *mut ffi::sqlite3_vfs, out: *mut i64) -> c_int {
    let o = orig(v);
    (*o).xCurrentTimeInt64.unwrap()(o, out)
}

/// 註冊 "tndb" 讀寫層（不設為預設）。可重複呼叫。
pub fn register() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| unsafe {
        ffi::sqlite3_initialize();
        let o = ffi::sqlite3_vfs_find(std::ptr::null());
        assert!(!o.is_null(), "找不到預設 VFS");
        let mut v: ffi::sqlite3_vfs = *o;
        v.iVersion = (*o).iVersion.min(2);
        v.szOsFile = prefix() as c_int + (*o).szOsFile;
        v.pNext = std::ptr::null_mut();
        v.zName = VFS_NAME_C.as_ptr();
        v.pAppData = o as *mut c_void;
        v.xOpen = Some(v_open);
        v.xDelete = Some(v_delete);
        v.xAccess = Some(v_access);
        v.xFullPathname = Some(v_full_pathname);
        // 不支援載入擴充功能（程式沒有使用）
        v.xDlOpen = None;
        v.xDlError = None;
        v.xDlSym = None;
        v.xDlClose = None;
        v.xRandomness = Some(v_randomness);
        v.xSleep = Some(v_sleep);
        v.xCurrentTime = Some(v_current_time);
        v.xGetLastError = Some(v_get_last_error);
        v.xCurrentTimeInt64 = if v.iVersion >= 2 {
            Some(v_current_time_i64)
        } else {
            None
        };
        v.xSetSystemCall = None;
        v.xGetSystemCall = None;
        v.xNextSystemCall = None;
        let rc = ffi::sqlite3_vfs_register(Box::leak(Box::new(v)), 0);
        assert_eq!(rc, ffi::SQLITE_OK);
    });
}

/// SQLite 在這個作業系統上的預設讀寫層名稱，用來開啟沒有檔頭的 `.db`。
pub fn default_name() -> Option<String> {
    // SAFETY: 讀寫層一旦註冊就不會消失，名稱是以 NUL 結尾的字串
    unsafe {
        ffi::sqlite3_initialize();
        let vfs = ffi::sqlite3_vfs_find(std::ptr::null());
        if vfs.is_null() {
            return None;
        }
        std::ffi::CStr::from_ptr((*vfs).zName)
            .to_str()
            .ok()
            .map(str::to_owned)
    }
}

fn main_name() -> *const c_char {
    c"main".as_ptr()
}

pub fn read_header_bytes(conn: &Connection) -> Result<[u8; HEADER_SIZE], String> {
    let mut b = [0u8; HEADER_SIZE];
    let rc = unsafe {
        ffi::sqlite3_file_control(
            conn.handle(),
            main_name(),
            FCNTL_READ_HEADER,
            b.as_mut_ptr() as *mut c_void,
        )
    };
    if rc != ffi::SQLITE_OK {
        return Err(format!("讀取檔頭失敗 (rc={rc})"));
    }
    Ok(b)
}

pub fn read_header(conn: &Connection) -> Result<Header, String> {
    Header::from_bytes(&read_header_bytes(conn)?)
}

pub fn write_header(conn: &Connection, h: &Header) -> Result<(), String> {
    let mut b = h.to_bytes();
    let rc = unsafe {
        ffi::sqlite3_file_control(
            conn.handle(),
            main_name(),
            FCNTL_WRITE_HEADER,
            b.as_mut_ptr() as *mut c_void,
        )
    };
    if rc != ffi::SQLITE_OK {
        return Err(format!("寫入檔頭失敗 (rc={rc})"));
    }
    Ok(())
}
