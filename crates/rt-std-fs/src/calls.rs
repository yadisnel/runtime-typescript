//! The operations that `std/fs/` asks for (`contracts/api-rt-abi-calls.md`), numbered as in its `calls.ts`.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use rt_abi::calls::{Answer, Arguments, Asked, AtEnd, Ended, Module, Table};

use crate::error::Error;
use crate::handle::{Handle, OpenHow};
use crate::ops::{self, CopyOptions, EINVAL, Info, Kind, Nanoseconds, RemoveOptions, Walk, WriteOptions};
use crate::temp::Temporaries;
use crate::way::{self, blocking};

/// The module that `rt_fs_module` gives.
pub static MODULE: Module = Module { start: way::start, now, stop, at_end: AtEnd::stops };

/// An operation; its number is its place. The comments say what each one takes and what it gives. A mode or a position
/// that the program did not give is -1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Gives the working folder, at once.
    WorkingFolder,
    /// Takes a path and gives the bytes of the file.
    Read,
    /// Takes a path, the bytes, a mode, and whether to append, to replace at once and to wait for the disk.
    Write,
    /// Takes a path and gives 1 when it is there.
    Exists,
    /// Takes a path and gives the integers of an [`Info`], through links.
    Stat,
    /// The same without following a link.
    Lstat,
    /// Takes a path and whether to go into its folders, and gives the number of the walk.
    Walk,
    /// Takes a walk and gives the next names: the kind of each one, and its name and its path.
    WalkNext,
    /// Ends a walk, at once.
    WalkEnd,
    /// Takes a path, whether to make those above and a mode.
    MakeFolder,
    /// Takes a path, whether to remove what it has and whether it may be missing.
    Remove,
    /// Takes two paths.
    Rename,
    /// Takes two paths, whether to copy what a folder has and whether to replace.
    Copy,
    /// Takes what the link names and its path.
    MakeLink,
    /// Takes a path and gives what the link names.
    ReadLink,
    /// Takes a path and gives the one without links.
    RealPath,
    /// Takes a path and a mode.
    SetMode,
    /// Takes a path, a user and a group.
    SetOwner,
    /// Takes a path and two times, each one in seconds and nanoseconds: the last read and the last change.
    SetTimes,
    /// Takes the start of the name and gives the path.
    TemporaryFolder,
    /// Takes the start and the end of the name and gives the path.
    TemporaryFile,
    /// Takes the path of a temporary and removes it.
    TemporaryEnd,
    /// Takes a path and whether to watch its folders, and gives the number of the watch.
    Watch,
    /// Takes a watch and gives the next event: its kind, its path and the one before; no kind at the end.
    WatchNext,
    /// Ends a watch, at once.
    WatchEnd,
    /// Takes a path, the flags of [`OpenHow`] and a mode, and gives the number of the handle.
    Open,
    /// Takes a handle, a count of bytes and a position, and gives the bytes.
    HandleRead,
    /// Takes a handle, a position and the bytes, and gives how many it wrote.
    HandleWrite,
    /// Takes a handle and gives the bytes from its cursor on.
    HandleReadAll,
    /// Takes a handle and gives the integers of an [`Info`].
    HandleStat,
    /// Takes a handle and a length.
    HandleTruncate,
    /// Takes a handle and sends its bytes to the disk.
    HandleSync,
    /// Closes a handle, at once.
    HandleClose,
}

impl Operation {
    /// Every operation, in the order of its number.
    pub const ALL: [Self; 33] = [
        Self::WorkingFolder,
        Self::Read,
        Self::Write,
        Self::Exists,
        Self::Stat,
        Self::Lstat,
        Self::Walk,
        Self::WalkNext,
        Self::WalkEnd,
        Self::MakeFolder,
        Self::Remove,
        Self::Rename,
        Self::Copy,
        Self::MakeLink,
        Self::ReadLink,
        Self::RealPath,
        Self::SetMode,
        Self::SetOwner,
        Self::SetTimes,
        Self::TemporaryFolder,
        Self::TemporaryFile,
        Self::TemporaryEnd,
        Self::Watch,
        Self::WatchNext,
        Self::WatchEnd,
        Self::Open,
        Self::HandleRead,
        Self::HandleWrite,
        Self::HandleReadAll,
        Self::HandleStat,
        Self::HandleTruncate,
        Self::HandleSync,
        Self::HandleClose,
    ];

    fn of(asked: &Asked) -> Option<Self> {
        usize::try_from(asked.operation).ok().and_then(|at| Self::ALL.get(at).copied())
    }
}

/// How many names of a folder an answer has.
const BATCH: usize = 256;
/// An integer that the program did not give.
const NONE: i64 = -1;
const NANOS_PER_SECOND: Nanoseconds = 1_000_000_000;

/// What the program has open in a core.
#[derive(Default)]
struct Open {
    walks: Table<Walk>,
    handles: Table<Handle>,
    temporaries: Temporaries,
}

thread_local! {
    static OPEN: RefCell<Open> = RefCell::default();
}

fn stop() {
    drop(OPEN.take());
    way::stop();
}

type Given = Result<Answer, Error>;

fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// A count as the program takes it.
fn count<T: TryInto<i64>>(value: T) -> i64 {
    value.try_into().unwrap_or(i64::MAX)
}

/// The next integer of `syscall`, or nothing for the -1 of one that the program did not give.
///
/// # Errors
///
/// `EINVAL` for another one that the operation does not take, as a negative one.
fn given_to<T: TryFrom<i64>>(syscall: &'static str, path: &Path, given: &mut Arguments) -> Result<Option<T>, Error> {
    let number = given.number();
    if number == NONE {
        return Ok(None);
    }
    T::try_from(number).map(Some).map_err(|_| Error::system(EINVAL, syscall, path))
}

/// The next integer of `syscall`, which the program has to give.
fn needed<T: TryFrom<i64>>(syscall: &'static str, path: &Path, given: &mut Arguments) -> Result<T, Error> {
    given_to(syscall, path, given)?.ok_or_else(|| Error::system(EINVAL, syscall, path))
}

/// The next user or group: its 32 bits, as `stat` gives them, or nothing for -1.
fn owner(given: &mut Arguments) -> Option<u32> {
    i32::try_from(given.number()).ok().filter(|&id| i64::from(id) != NONE).map(i32::cast_unsigned)
}

fn time(given: &mut Arguments) -> Nanoseconds {
    let seconds = Nanoseconds::from(given.number());
    seconds * NANOS_PER_SECOND + Nanoseconds::from(given.number())
}

/// The answer of a call that failed: the number of the error; its message, its code, the path and the system call.
#[must_use]
pub fn failed(error: &Error) -> Answer {
    let (path, syscall, errno) = match error {
        Error::System(e) => (e.path.clone(), e.syscall, e.errno),
        Error::UnsafeRemove(path) => (path.clone(), "", 0),
        Error::InvalidPath => (String::new(), "", 0),
    };
    let texts = vec![error.to_string(), error.code().to_owned(), path, syscall.to_owned()];
    Answer { numbers: vec![errno.into()], texts, ..Answer::default() }
}

/// A call that this crate does not know, or of something that is closed.
#[must_use]
pub fn closed() -> Error {
    const EBADF: i32 = 9;
    Error::system(EBADF, "fcntl", Path::new(""))
}

fn now(asked: Asked) -> Ended {
    let operation = Operation::of(&asked);
    let mut given = asked.arguments();
    let answer = match operation {
        Some(Operation::WorkingFolder) => std::env::current_dir()
            .map(|folder| Answer::of_texts(vec![path_text(&folder)]))
            .map_err(Error::of("getcwd", Path::new("."))),
        Some(Operation::WalkEnd) => {
            OPEN.with_borrow_mut(|open| drop(open.walks.take(given.number())));
            Ok(Answer::default())
        }
        Some(Operation::HandleClose) => {
            OPEN.with_borrow_mut(|open| drop(open.handles.take(given.number())));
            Ok(Answer::default())
        }
        Some(Operation::WatchEnd) => {
            way::unwatch(given.number());
            Ok(Answer::default())
        }
        _ => Err(closed()),
    };
    answer.map_err(|error| failed(&error))
}

/// Runs the operation that a call asks for.
pub(crate) async fn serve(asked: Asked) -> Ended {
    let Some(operation) = Operation::of(&asked) else { return Err(failed(&closed())) };
    let given = asked.arguments();
    let answer = match operation {
        Operation::Read
        | Operation::Write
        | Operation::Exists
        | Operation::Stat
        | Operation::Lstat
        | Operation::ReadLink
        | Operation::RealPath => about_file(operation, given).await,
        Operation::Walk | Operation::WalkNext => walk(operation, given).await,
        Operation::TemporaryFolder | Operation::TemporaryFile | Operation::TemporaryEnd => {
            temporary(operation, given).await
        }
        Operation::Watch | Operation::WatchNext => watch(operation, given).await,
        Operation::Open => open(given).await,
        Operation::HandleRead
        | Operation::HandleWrite
        | Operation::HandleReadAll
        | Operation::HandleStat
        | Operation::HandleTruncate
        | Operation::HandleSync => on_handle(operation, given).await,
        _ => change(operation, given).await,
    };
    answer.map_err(|error| failed(&error))
}

fn numbers_of(info: &Info) -> Vec<i64> {
    let seconds = |time: Nanoseconds| count(time.div_euclid(NANOS_PER_SECOND));
    let rest = |time: Nanoseconds| count(time.rem_euclid(NANOS_PER_SECOND));
    let times = [info.modified, info.accessed, info.changed, info.created.unwrap_or_default()];
    let mut numbers = vec![count(info.size), number_of(info.kind), info.mode.into()];
    numbers.extend(times.into_iter().flat_map(|time| [seconds(time), rest(time)]));
    // The numbers of files and file systems are of 64 bits without a sign: the program gets their bits.
    let bits = [info.inode.cast_signed(), info.device.cast_signed()];
    numbers.extend([i64::from(info.created.is_some()), info.user.into(), info.group.into(), bits[0], bits[1]]);
    numbers.push(count(info.links));
    numbers
}

/// The place of a kind in the list of `std/fs/info.ts`.
fn number_of(kind: Kind) -> i64 {
    match kind {
        Kind::File => 0,
        Kind::Folder => 1,
        Kind::Link => 2,
        Kind::Other => 3,
    }
}

/// What reads or writes a whole file, or says something of it.
async fn about_file(operation: Operation, mut given: Arguments) -> Given {
    let path = PathBuf::from(given.text());
    if operation == Operation::Read {
        return way::read(path).await.map(Answer::of_bytes);
    }
    if operation == Operation::Write {
        let mode = given_to("openat", &path, &mut given)?;
        let (append, atomic, sync) = (given.flag(), given.flag(), given.flag());
        let how = WriteOptions { mode, append, atomic, sync };
        return way::write(path, given.data(), how).await.map(|()| Answer::default());
    }
    let name = path.clone();
    // An answer may have objects of the heap, so the pool gives its parts.
    let (numbers, texts) = blocking(&path, move || match operation {
        Operation::Exists => ops::exists(&name).map(|is_there| (vec![is_there.into()], vec![])),
        Operation::Stat => ops::stat(&name).map(|info| (numbers_of(&info), vec![])),
        Operation::Lstat => ops::lstat(&name).map(|info| (numbers_of(&info), vec![])),
        Operation::ReadLink => ops::read_link(&name).map(|named| (vec![], vec![path_text(&named)])),
        _ => ops::real_path(&name).map(|real| (vec![], vec![path_text(&real)])),
    })
    .await?;
    Ok(Answer { numbers, texts, ..Answer::default() })
}

/// What changes the names of the file system or what it knows of a file.
async fn change(operation: Operation, mut given: Arguments) -> Given {
    let path = PathBuf::from(given.text());
    let name = path.clone();
    let changed = blocking(&path, move || match operation {
        Operation::MakeFolder => {
            let recursive = given.flag();
            ops::make_folder(&name, recursive, given_to("mkdir", &name, &mut given)?)
        }
        Operation::Remove => {
            let how = RemoveOptions { recursive: given.flag(), force: given.flag() };
            let folder = std::env::current_dir().ok();
            ops::remove(&name, how, folder.as_deref())
        }
        Operation::Rename => ops::rename(&name, Path::new(&given.text())),
        Operation::Copy => {
            let how = CopyOptions { recursive: given.flag(), overwrite: given.flag() };
            ops::copy(&name, Path::new(&given.text()), how)
        }
        Operation::MakeLink => ops::make_link(&name, Path::new(&given.text())),
        Operation::SetMode => ops::set_mode(&name, needed("chmod", &name, &mut given)?),
        Operation::SetOwner => ops::set_owner(&name, owner(&mut given), owner(&mut given)),
        Operation::SetTimes => ops::set_times(&name, time(&mut given), time(&mut given)),
        _ => Err(closed()),
    });
    changed.await.map(|()| Answer::default())
}

async fn walk(operation: Operation, mut given: Arguments) -> Given {
    if operation == Operation::Walk {
        let path = PathBuf::from(given.text());
        let name = path.clone();
        let walk = blocking(&path, move || Walk::new(&name, given.flag())).await?;
        return Ok(Answer::of_numbers(vec![OPEN.with_borrow_mut(|open| open.walks.add(walk))]));
    }
    let id = given.number();
    let mut walk = OPEN.with_borrow_mut(|open| open.walks.take(id)).ok_or_else(closed)?;
    let (walk, entries) = blocking(Path::new(""), move || {
        let entries = walk.next_batch(BATCH)?;
        Ok((walk, entries))
    })
    .await?;
    OPEN.with_borrow_mut(|open| open.walks.put_back(id, walk));
    Ok(Answer {
        numbers: entries.iter().map(|entry| number_of(entry.kind)).collect(),
        texts: entries.into_iter().flat_map(|entry| [entry.name, path_text(&entry.path)]).collect(),
        ..Answer::default()
    })
}

/// The calls of the pool work on a set of their own, which joins that of the core.
async fn temporary(operation: Operation, mut given: Arguments) -> Given {
    let folder = std::env::temp_dir();
    let (one, other) = (given.text(), given.text());
    if operation == Operation::TemporaryEnd {
        let path = PathBuf::from(one);
        let mut own = OPEN.with_borrow_mut(|open| open.temporaries.split(&path));
        return blocking(&path.clone(), move || own.remove(&path)).await.map(|()| Answer::default());
    }
    let parent = folder.clone();
    let (made, path) = blocking(&folder, move || {
        let mut made = Temporaries::default();
        let path = match operation {
            Operation::TemporaryFolder => made.folder(&parent, &one),
            _ => made.file(&parent, &one, &other),
        }?;
        Ok((made, path))
    })
    .await?;
    OPEN.with_borrow_mut(|open| open.temporaries.join(made));
    Ok(Answer::of_texts(vec![path_text(&path)]))
}

async fn watch(operation: Operation, mut given: Arguments) -> Given {
    if operation == Operation::Watch {
        let path = PathBuf::from(given.text());
        return way::watch(path, given.flag()).await.map(|id| Answer::of_numbers(vec![id]));
    }
    let Some(event) = way::next_event(given.number()).await? else { return Ok(Answer::default()) };
    let from = event.from.as_deref().map(path_text).unwrap_or_default();
    Ok(Answer { numbers: vec![event.kind as i64], texts: vec![path_text(&event.path), from], ..Answer::default() })
}

async fn open(mut given: Arguments) -> Given {
    let path = PathBuf::from(given.text());
    let how = OpenHow::from_bits(given.number());
    let mode = given_to("openat", &path, &mut given)?;
    let handle = Handle::open(path, how, mode).await?;
    Ok(Answer::of_numbers(vec![OPEN.with_borrow_mut(|open| open.handles.add(handle))]))
}

async fn on_handle(operation: Operation, mut given: Arguments) -> Given {
    let id = given.number();
    let handle = OPEN.with_borrow(|open| open.handles.get(id).cloned()).ok_or_else(closed)?;
    match operation {
        Operation::HandleRead => {
            let length = needed("read", &handle.path, &mut given)?;
            let at = given_to("pread", &handle.path, &mut given)?;
            handle.read(length, at).await.map(Answer::of_bytes)
        }
        Operation::HandleWrite => {
            let at = given_to("pwrite", &handle.path, &mut given)?;
            handle.write(given.data(), at).await.map(|written| Answer::of_numbers(vec![count(written)]))
        }
        Operation::HandleReadAll => handle.read_all().await.map(Answer::of_bytes),
        Operation::HandleStat => handle.info().await.map(|info| Answer::of_numbers(numbers_of(&info))),
        Operation::HandleTruncate => {
            let length = needed("ftruncate", &handle.path, &mut given)?;
            handle.truncate(length).await.map(|()| Answer::default())
        }
        _ => handle.sync().await.map(|()| Answer::default()),
    }
}
