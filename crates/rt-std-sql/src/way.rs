//! Where the calls of a database that stop their thread run: in the blocking pool on a core of the runtime, and in the
//! thread that asks elsewhere, as in the programs of the tests of the compiler, which run without the engine.

use std::pin::pin;
use std::task::{Context, Poll, Waker};

use rt_abi::calls::{Answer, Asked, finish, finish_later};
#[cfg(target_os = "linux")]
use rt_engine::engine::core::reactor::engine_is_ready;

use crate::calls::{is_wait, serve};
use crate::failure::Failure;

/// Runs the operation that a call asks for, and ends the call.
pub(crate) fn start(asked: Asked) {
    #[cfg(target_os = "linux")]
    if engine_is_ready() {
        return rt_runtime::calls::run(asked.id, serve(asked));
    }
    let id = asked.id;
    if is_wait(&asked) {
        return finish_later(id, serve(asked));
    }
    let ended = pin!(serve(asked)).poll(&mut Context::from_waker(Waker::noop()));
    // Nothing else waits here.
    finish(id, if let Poll::Ready(ended) = ended { ended } else { Err(Answer::default()) });
}

/// Runs `call` where it may block.
pub(crate) async fn blocking<T: Send + 'static>(
    call: impl FnOnce() -> Result<T, Failure> + Send + 'static,
) -> Result<T, Failure> {
    #[cfg(target_os = "linux")]
    if engine_is_ready() {
        let refused = |error: &dyn std::fmt::Display| Failure::new(crate::failure::code::CONNECTION, error.to_string());
        return rt_runtime::spawn_blocking(call).await.unwrap_or_else(|error| Err(refused(&error)));
    }
    std::future::ready(call()).await
}
