//! The sections that rt adds to an executable (FR-004).

use rtc_diag::{Code, Diagnostic};

/// The most that `.rt_assets` holds: its entries give places with 32 bits.
pub const MAX_ASSETS: u64 = 1 << 32;

/// Whether assets of `size` bytes in all fit inside the executable.
///
/// # Errors
///
/// `build::assets-too-large`.
pub fn check_assets(size: u64) -> Result<(), Box<Diagnostic>> {
    if size <= MAX_ASSETS {
        return Ok(());
    }
    let message = format!("the assets to embed take {size} bytes, and an executable holds {MAX_ASSETS}");
    Err(Box::new(Code::BuildAssetsTooLarge.diagnostic(message)))
}
