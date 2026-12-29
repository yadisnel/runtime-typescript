//! The operations that `std/storage/` asks for (010 `contracts/api-rt-abi-calls.md`), numbered as in its `calls.ts`.

use rt_abi::calls::{Answer, Arguments, Asked, Ended, Module};
#[cfg(target_os = "linux")]
use rt_engine::engine::core::reactor::engine_is_ready;

use crate::image::{Error, Fit, Format, MOST_PIXELS, Options, probe, transform};

/// The module that `rt_storage_module` gives.
pub static MODULE: Module = Module { start, now, stop: || {} };

/// Takes an image and gives its width, its height and the name of its format; nothing when it is none. It never waits.
pub const PROBE: i64 = 0;
/// Takes the width, the height, the fit, the format and the quality, where a number below zero is one that the program
/// did not give, and an image. Gives the new file and its length.
pub const TRANSFORM: i64 = 1;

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

/// Runs an operation, in the blocking pool on a core of the runtime.
///
/// # Errors
///
/// The message and the code of the error.
pub async fn serve(asked: Asked) -> Ended {
    if asked.operation != TRANSFORM {
        return Err(unknown());
    }
    #[cfg(target_os = "linux")]
    if engine_is_ready() {
        let made = rt_runtime::spawn_blocking(move || transformed(asked)).await;
        return answered(made.map_err(|error| failed("ERR_STORAGE_CALL", error.to_string()))?);
    }
    std::future::ready(answered(transformed(asked))).await
}

/// Runs an operation that never waits.
///
/// # Errors
///
/// The message and the code of the error.
pub fn now(asked: Asked) -> Ended {
    if asked.operation != PROBE {
        return Err(unknown());
    }
    let Some((format, width, height)) = probe(&asked.arguments().data()) else { return Ok(Answer::default()) };
    Ok(Answer { numbers: vec![width.into(), height.into()], ..Answer::of_texts(vec![format.name().to_owned()]) })
}
