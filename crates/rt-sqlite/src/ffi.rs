//! The functions of `sqlite3.h` that the crate calls, and the two handles that own what they open.
//!
//! The library is built with `SQLITE_THREADSAFE=1`, so its functions can be called from any thread. The texts that it lends
//! last until the next call on their handle, and every function here copies them before it returns.
#![expect(unsafe_code)]

use std::ffi::{CStr, c_char, c_int, c_uchar, c_void};
use std::ptr::{self, NonNull};

use crate::{Error, Value};

#[repr(C)]
struct Sqlite3 {
    _opaque: [u8; 0],
}

#[repr(C)]
struct Sqlite3Stmt {
    _opaque: [u8; 0],
}

#[repr(C)]
struct Sqlite3Backup {
    _opaque: [u8; 0],
}

pub const OK: c_int = 0;
pub const MISUSE: c_int = 21;
const NOMEM: c_int = 7;
const ROW: c_int = 100;
const DONE: c_int = 101;

pub const OPEN_READONLY: c_int = 0x1;
pub const OPEN_READWRITE: c_int = 0x2;
pub const OPEN_CREATE: c_int = 0x4;

/// The statement will be used many times.
const PREPARE_PERSISTENT: u32 = 1;
/// `SQLITE_TRANSIENT`: the library copies the bytes before it returns. It is a number in the place of a function.
const TRANSIENT: isize = -1;
const UTF8: c_uchar = 1;

const INTEGER: c_int = 1;
const FLOAT: c_int = 2;
const TEXT: c_int = 3;
const BLOB: c_int = 4;

unsafe extern "C" {
    fn sqlite3_open_v2(path: *const c_char, db: *mut *mut Sqlite3, flags: c_int, vfs: *const c_char) -> c_int;
    fn sqlite3_close_v2(db: *mut Sqlite3) -> c_int;
    fn sqlite3_busy_timeout(db: *mut Sqlite3, millis: c_int) -> c_int;
    fn sqlite3_extended_errcode(db: *mut Sqlite3) -> c_int;
    fn sqlite3_errmsg(db: *mut Sqlite3) -> *const c_char;
    fn sqlite3_errstr(code: c_int) -> *const c_char;
    fn sqlite3_error_offset(db: *mut Sqlite3) -> c_int;
    fn sqlite3_changes64(db: *mut Sqlite3) -> i64;
    fn sqlite3_total_changes64(db: *mut Sqlite3) -> i64;
    fn sqlite3_last_insert_rowid(db: *mut Sqlite3) -> i64;
    fn sqlite3_get_autocommit(db: *mut Sqlite3) -> c_int;
    fn sqlite3_prepare_v3(
        db: *mut Sqlite3,
        sql: *const c_char,
        length: c_int,
        flags: u32,
        statement: *mut *mut Sqlite3Stmt,
        tail: *mut *const c_char,
    ) -> c_int;
    fn sqlite3_db_handle(statement: *mut Sqlite3Stmt) -> *mut Sqlite3;
    fn sqlite3_step(statement: *mut Sqlite3Stmt) -> c_int;
    fn sqlite3_reset(statement: *mut Sqlite3Stmt) -> c_int;
    fn sqlite3_clear_bindings(statement: *mut Sqlite3Stmt) -> c_int;
    fn sqlite3_finalize(statement: *mut Sqlite3Stmt) -> c_int;
    fn sqlite3_bind_parameter_count(statement: *mut Sqlite3Stmt) -> c_int;
    fn sqlite3_bind_null(statement: *mut Sqlite3Stmt, at: c_int) -> c_int;
    fn sqlite3_bind_int64(statement: *mut Sqlite3Stmt, at: c_int, value: i64) -> c_int;
    fn sqlite3_bind_double(statement: *mut Sqlite3Stmt, at: c_int, value: f64) -> c_int;
    fn sqlite3_bind_text64(
        statement: *mut Sqlite3Stmt,
        at: c_int,
        text: *const c_char,
        length: u64,
        destructor: isize,
        encoding: c_uchar,
    ) -> c_int;
    fn sqlite3_bind_blob64(
        statement: *mut Sqlite3Stmt,
        at: c_int,
        bytes: *const c_void,
        length: u64,
        destructor: isize,
    ) -> c_int;
    fn sqlite3_column_count(statement: *mut Sqlite3Stmt) -> c_int;
    fn sqlite3_column_name(statement: *mut Sqlite3Stmt, at: c_int) -> *const c_char;
    fn sqlite3_column_decltype(statement: *mut Sqlite3Stmt, at: c_int) -> *const c_char;
    fn sqlite3_column_table_name(statement: *mut Sqlite3Stmt, at: c_int) -> *const c_char;
    fn sqlite3_column_origin_name(statement: *mut Sqlite3Stmt, at: c_int) -> *const c_char;
    fn sqlite3_column_type(statement: *mut Sqlite3Stmt, at: c_int) -> c_int;
    fn sqlite3_column_int64(statement: *mut Sqlite3Stmt, at: c_int) -> i64;
    fn sqlite3_column_double(statement: *mut Sqlite3Stmt, at: c_int) -> f64;
    fn sqlite3_column_text(statement: *mut Sqlite3Stmt, at: c_int) -> *const c_uchar;
    fn sqlite3_column_blob(statement: *mut Sqlite3Stmt, at: c_int) -> *const c_void;
    fn sqlite3_column_bytes(statement: *mut Sqlite3Stmt, at: c_int) -> c_int;
    fn sqlite3_backup_init(
        to: *mut Sqlite3,
        to_name: *const c_char,
        from: *mut Sqlite3,
        from_name: *const c_char,
    ) -> *mut Sqlite3Backup;
    fn sqlite3_backup_step(backup: *mut Sqlite3Backup, pages: c_int) -> c_int;
    fn sqlite3_backup_finish(backup: *mut Sqlite3Backup) -> c_int;
}

/// Copies a text that the library lends, or `None` when it has none.
///
/// # Safety
///
/// `text` is null or a text of the library that ends in a zero and that no call has freed.
unsafe fn copy(text: *const c_char) -> Option<String> {
    // SAFETY: the caller says that a text that is not null ends in a zero and is alive.
    (!text.is_null()).then(|| unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned())
}

/// An open database.
#[derive(Debug)]
pub struct Database(NonNull<Sqlite3>);

// SAFETY: the library is serialized, so a connection can go to another thread. It is not `Sync`: the message of an error is
// read in a second call, and another thread could change it in between.
unsafe impl Send for Database {}

impl Drop for Database {
    fn drop(&mut self) {
        // SAFETY: the handle is open, and nobody uses it after this. With statements left, the library frees it when the
        // last one ends.
        unsafe { sqlite3_close_v2(self.0.as_ptr()) };
    }
}

impl Database {
    pub fn open(path: &CStr, flags: c_int) -> Result<Self, Error> {
        let mut db = ptr::null_mut();
        // SAFETY: the path ends in a zero, `db` is a place for the handle, and a null name is the default file system.
        let code = unsafe { sqlite3_open_v2(path.as_ptr(), &raw mut db, flags, ptr::null()) };
        // The handle exists even when the file did not open, and it has the message.
        let db = Self(NonNull::new(db).ok_or_else(|| Error::of(NOMEM))?);
        if code == OK { Ok(db) } else { Err(db.error()) }
    }

    /// The error of the last call.
    pub fn error(&self) -> Error {
        let db = self.0.as_ptr();
        // SAFETY: the handle is open, and the message is copied before any other call.
        let (code, message, offset) =
            unsafe { (sqlite3_extended_errcode(db), copy(sqlite3_errmsg(db)), sqlite3_error_offset(db)) };
        Error { code, message: message.unwrap_or_default(), offset: usize::try_from(offset).ok() }
    }

    pub fn check(&self, code: c_int) -> Result<(), Error> {
        if code == OK { Ok(()) } else { Err(self.error()) }
    }

    pub fn set_busy_timeout(&self, millis: c_int) -> Result<(), Error> {
        // SAFETY: the handle is open.
        self.check(unsafe { sqlite3_busy_timeout(self.0.as_ptr(), millis) })
    }

    /// The rows of the last statement that changed any, and those of all of them.
    pub fn changes(&self) -> (i64, i64) {
        // SAFETY: the handle is open.
        unsafe { (sqlite3_changes64(self.0.as_ptr()), sqlite3_total_changes64(self.0.as_ptr())) }
    }

    pub fn last_insert_id(&self) -> i64 {
        // SAFETY: the handle is open.
        unsafe { sqlite3_last_insert_rowid(self.0.as_ptr()) }
    }

    pub fn is_in_transaction(&self) -> bool {
        // SAFETY: the handle is open.
        unsafe { sqlite3_get_autocommit(self.0.as_ptr()) == 0 }
    }

    /// Prepares the first statement of a text, or `None` when it has only spaces and comments. The number is where the
    /// next one starts.
    pub fn prepare(&self, sql: &str) -> Result<(Option<Prepared>, usize), Error> {
        let length = c_int::try_from(sql.len()).map_err(|_| Error::of(MISUSE))?;
        let (mut statement, mut tail) = (ptr::null_mut(), ptr::null());
        let start = sql.as_ptr().cast::<c_char>();
        // SAFETY: the handle is open, the text has `length` bytes, and the two places are for the answers.
        let code = unsafe {
            let flags = PREPARE_PERSISTENT;
            sqlite3_prepare_v3(self.0.as_ptr(), start, length, flags, &raw mut statement, &raw mut tail)
        };
        self.check(code)?;
        Ok((NonNull::new(statement).map(Prepared), tail.addr().saturating_sub(start.addr()).min(sql.len())))
    }

    /// Copies the database into another one, all at once.
    pub fn copy_into(&self, to: &Self) -> Result<(), Error> {
        let name = c"main".as_ptr();
        // SAFETY: both handles are open and stay so until the end of the copy, which happens here.
        let code = unsafe {
            let backup = sqlite3_backup_init(to.0.as_ptr(), name, self.0.as_ptr(), name);
            if backup.is_null() {
                return Err(to.error());
            }
            sqlite3_backup_step(backup, -1);
            // It gives the error of the step too.
            sqlite3_backup_finish(backup)
        };
        to.check(code)
    }
}

/// A statement that is ready. It can end after its connection, and in another thread.
#[derive(Debug)]
pub struct Prepared(NonNull<Sqlite3Stmt>);

// SAFETY: the library is serialized, and a statement has no state of a thread.
unsafe impl Send for Prepared {}

impl Drop for Prepared {
    fn drop(&mut self) {
        // SAFETY: the statement was not freed, and nobody uses it after this. The error is that of its last run.
        unsafe { sqlite3_finalize(self.0.as_ptr()) };
    }
}

impl Prepared {
    pub fn is_of(&self, db: &Database) -> bool {
        // SAFETY: the statement was not freed.
        unsafe { sqlite3_db_handle(self.0.as_ptr()) == db.0.as_ptr() }
    }

    pub fn parameters(&self) -> usize {
        // SAFETY: the statement was not freed.
        usize::try_from(unsafe { sqlite3_bind_parameter_count(self.0.as_ptr()) }).unwrap_or(0)
    }

    /// Forgets the run and its parameters. The error of the run was given already.
    pub fn reset(&mut self) {
        // SAFETY: the statement was not freed.
        unsafe {
            sqlite3_reset(self.0.as_ptr());
            sqlite3_clear_bindings(self.0.as_ptr());
        }
    }

    /// Gives a value to the parameter in a place, from 1.
    pub fn bind(&mut self, at: c_int, value: &Value) -> c_int {
        let statement = self.0.as_ptr();
        // SAFETY: the statement was not freed. The library checks the place, and it copies the bytes, whose length is theirs.
        unsafe {
            match value {
                Value::Null => sqlite3_bind_null(statement, at),
                Value::Integer(value) => sqlite3_bind_int64(statement, at, *value),
                Value::Real(value) => sqlite3_bind_double(statement, at, *value),
                Value::Text(text) => {
                    sqlite3_bind_text64(statement, at, text.as_ptr().cast(), text.len() as u64, TRANSIENT, UTF8)
                }
                Value::Blob(bytes) => {
                    sqlite3_bind_blob64(statement, at, bytes.as_ptr().cast(), bytes.len() as u64, TRANSIENT)
                }
            }
        }
    }

    /// Goes to the next row: `None` when there are no more, or the code of an error.
    pub fn step(&mut self) -> Result<Option<Vec<Value>>, c_int> {
        // SAFETY: the statement was not freed.
        match unsafe { sqlite3_step(self.0.as_ptr()) } {
            ROW => (0..self.width()).map(|at| self.value(at).ok_or(NOMEM)).collect::<Result<_, _>>().map(Some),
            DONE => Ok(None),
            code => Err(code),
        }
    }

    pub fn width(&self) -> c_int {
        // SAFETY: the statement was not freed.
        unsafe { sqlite3_column_count(self.0.as_ptr()) }
    }

    /// The name of a column, the type that its table declares, the name of its table and the one that it has there.
    pub fn column(&self, at: c_int) -> [Option<String>; 4] {
        let statement = self.0.as_ptr();
        // SAFETY: the statement was not freed, the library checks the place, and each text is copied before the next call.
        unsafe {
            [
                copy(sqlite3_column_name(statement, at)),
                copy(sqlite3_column_decltype(statement, at)),
                copy(sqlite3_column_table_name(statement, at)),
                copy(sqlite3_column_origin_name(statement, at)),
            ]
        }
    }

    /// A value of the row, or `None` when there was no memory for it.
    fn value(&self, at: c_int) -> Option<Value> {
        let statement = self.0.as_ptr();
        // SAFETY: the statement has a row, the library checks the place, and the bytes are copied before the next call. Their
        // length is asked after their address, as the library wants.
        unsafe {
            Some(match sqlite3_column_type(statement, at) {
                INTEGER => Value::Integer(sqlite3_column_int64(statement, at)),
                FLOAT => Value::Real(sqlite3_column_double(statement, at)),
                TEXT => {
                    let text = sqlite3_column_text(statement, at);
                    let bytes = NonNull::new(text.cast_mut())?;
                    let length = usize::try_from(sqlite3_column_bytes(statement, at)).ok()?;
                    let bytes = std::slice::from_raw_parts(bytes.as_ptr(), length).to_vec();
                    // The library does not check a text that another program wrote.
                    String::from_utf8(bytes).map_or_else(|error| Value::Blob(error.into_bytes()), Value::Text)
                }
                BLOB => {
                    let bytes = sqlite3_column_blob(statement, at).cast::<u8>();
                    let length = usize::try_from(sqlite3_column_bytes(statement, at)).ok()?;
                    match NonNull::new(bytes.cast_mut()) {
                        Some(bytes) => Value::Blob(std::slice::from_raw_parts(bytes.as_ptr(), length).to_vec()),
                        None if length == 0 => Value::Blob(Vec::new()),
                        None => return None,
                    }
                }
                _ => Value::Null,
            })
        }
    }
}

/// The text of a code.
pub fn describe(code: c_int) -> String {
    // SAFETY: the library has a text that never changes for every code.
    unsafe { copy(sqlite3_errstr(code)) }.unwrap_or_default()
}
