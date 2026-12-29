//! Work that would keep a core for too long.

use crate::error::StorageError;

/// Runs `f`, in the blocking pool when it `is_long` and this is a core.
pub(crate) async fn away<T: Send + 'static>(
    is_long: bool,
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, StorageError> {
    #[cfg(target_os = "linux")]
    if is_long && rt_engine::engine::core::reactor::engine_is_ready() {
        let made = rt_runtime::spawn_blocking(f).await;
        return made.map_err(|error| StorageError::new("ERR_STORAGE_CALL", error.to_string()));
    }
    let _ = is_long;
    std::future::ready(Ok(f())).await
}
