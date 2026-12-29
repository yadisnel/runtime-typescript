//! The operations that `std/storage/` asks for (010 `contracts/api-rt-abi-calls.md`), numbered as in its `calls.ts`.

use rt_abi::calls::{Answer, Arguments, Asked, Ended, Module};
#[cfg(target_os = "linux")]
use rt_engine::engine::core::reactor::engine_is_ready;

use crate::buckets;
use crate::image::{Error, Fit, Format, MOST_PIXELS, Options, probe, transform};
use crate::pool::away;

/// The module that `rt_storage_module` gives.
pub static MODULE: Module = Module { start, now, stop: buckets::stop };

/// An operation; its number is its place. The comments say what each one takes and what it gives. A number that the program
/// did not give is -1 and a text is empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Takes an image and gives its width, its height and the name of its format; nothing when it is none. It never waits.
    Probe,
    /// Takes the width, the height, the fit, the format and the quality, and an image. Gives the new file and its length.
    Transform,
    /// Takes whether the bucket goes in the path; and the name of the bucket, the region, the address of the server, the
    /// name of the key, the key and its token. Gives the number of the bucket. It never waits.
    OpenRemote,
    /// Takes a folder and the path of the server for its signed addresses, and gives the number of the bucket. It never
    /// waits.
    OpenLocal,
    /// Takes a bucket and the size of the object; and its key, its type, its caching, and the name and the value of its
    /// metadata. Gives the number of the upload. It never waits.
    Put,
    /// Takes an upload and bytes, and ends when more of them are wanted.
    Write,
    /// Takes an upload that has all its bytes, and gives the tag of the object.
    Finish,
    /// Takes an upload that will not have all its bytes. It never waits.
    Cancel,
    /// Takes a bucket, the first and the last byte, and the key. Gives the size of the object, the seconds of its last
    /// change and the number of what reads it; and its key, its tag, its type, its caching and its metadata. Gives nothing
    /// when there is none.
    Get,
    /// Takes what reads an object and gives its next bytes, none at the end, after which its number is of nothing.
    Read,
    /// Takes what reads an object that nobody will read. It never waits.
    Leave,
    /// Takes a bucket and a key, and gives what [`Operation::Get`] gives without what reads it.
    Head,
    /// Takes a bucket and the keys to delete.
    Delete,
    /// Takes a bucket; and a prefix, a delimiter and the token of a page. Gives how many objects there are, and the size and
    /// the seconds of the last change of each one; and the token of the next page, the key and the tag of each object, and
    /// the prefixes.
    List,
    /// Takes a bucket, the key of an object and that of its copy.
    Copy,
    /// Takes a bucket and the seconds; and the key. Gives an address.
    PresignGet,
    /// Takes a bucket, the seconds and the size; and the key and the type. Gives an address.
    PresignPut,
    /// Takes a bucket, the seconds and the largest size; and the key and how its type starts. Gives the address of a form,
    /// and the name and the value of each field.
    PresignPost,
    /// Takes the bucket of a folder; and the method, the key and the name and the value of the query of a request to a
    /// signed address. Gives the size that the object has to have, and its key and its type.
    Admit,
    /// Takes the bucket of a folder; and the policy and the signature of a form. Gives the largest size of the object, and
    /// its key and how its type starts.
    AdmitForm,
}

impl Operation {
    const ALL: [Self; 20] = [
        Self::Probe,
        Self::Transform,
        Self::OpenRemote,
        Self::OpenLocal,
        Self::Put,
        Self::Write,
        Self::Finish,
        Self::Cancel,
        Self::Get,
        Self::Read,
        Self::Leave,
        Self::Head,
        Self::Delete,
        Self::List,
        Self::Copy,
        Self::PresignGet,
        Self::PresignPut,
        Self::PresignPost,
        Self::Admit,
        Self::AdmitForm,
    ];

    fn of(asked: &Asked) -> Option<Self> {
        usize::try_from(asked.operation).ok().and_then(|at| Self::ALL.get(at).copied())
    }
}

fn failed(code: &str, message: String) -> Answer {
    Answer::of_texts(vec![message, code.to_owned()])
}

fn refused(error: Error) -> Answer {
    let code = match error {
        Error::Input => "ERR_IMAGE_INPUT",
        Error::TooLarge => "ERR_IMAGE_TOO_LARGE",
        Error::Options => "ERR_IMAGE_OPTIONS",
    };
    failed(code, error.to_string())
}

fn unknown() -> Answer {
    failed("ERR_STORAGE_CALL", "there is no such operation".to_owned())
}

/// The value of `all` whose place is the next number, or none when the program did not give it.
fn one_of<T: Copy>(given: &mut Arguments, all: &[T]) -> Option<T> {
    given.given::<usize>().and_then(|at| all.get(at).copied())
}

fn options(given: &mut Arguments) -> Options {
    Options {
        width: given.given(),
        height: given.given(),
        fit: one_of(given, &Fit::ALL).unwrap_or_default(),
        format: one_of(given, &Format::WRITTEN),
        // One that is out of the byte is out of the limits too.
        quality: given.given::<u32>().map(|quality| u8::try_from(quality).unwrap_or(u8::MAX)),
    }
}

/// The part that may run in another thread, which has no heap of the program.
fn transformed(asked: Asked) -> Result<Vec<u8>, Error> {
    let mut given = asked.arguments();
    let options = options(&mut given);
    transform(&given.data(), &options, MOST_PIXELS)
}

fn answered(made: Result<Vec<u8>, Error>) -> Ended {
    let file = made.map_err(refused)?;
    let length = i64::try_from(file.len()).unwrap_or(i64::MAX);
    Ok(Answer { numbers: vec![length], ..Answer::of_bytes(file) })
}

fn start(asked: Asked) {
    #[cfg(target_os = "linux")]
    if engine_is_ready() {
        return rt_runtime::calls::run(asked.id, serve(asked));
    }
    rt_abi::calls::finish_now(asked.id, serve(asked));
}

/// Runs an operation that waits. What would keep the core for long runs in the blocking pool.
///
/// # Errors
///
/// The message and the code of the error.
pub async fn serve(asked: Asked) -> Ended {
    match Operation::of(&asked) {
        Some(Operation::Transform) => answered(away(true, move || transformed(asked)).await?),
        Some(operation) => Ok(buckets::serve(operation, asked).await?),
        None => Err(unknown()),
    }
}

/// Runs an operation that never waits.
///
/// # Errors
///
/// The message and the code of the error.
pub fn now(asked: Asked) -> Ended {
    match Operation::of(&asked) {
        Some(Operation::Probe) => {}
        Some(operation) => return Ok(buckets::now(operation, asked)?),
        None => return Err(unknown()),
    }
    let Some((format, width, height)) = probe(&asked.arguments().data()) else { return Ok(Answer::default()) };
    Ok(Answer { numbers: vec![width.into(), height.into()], ..Answer::of_texts(vec![format.name().to_owned()]) })
}
