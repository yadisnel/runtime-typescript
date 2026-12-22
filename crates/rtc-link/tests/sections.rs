//! The sections that rt adds (FR-004).

use rtc_diag::Code;
use rtc_link::sections::{MAX_ASSETS, check_assets};

#[test]
fn assets_over_four_gibibytes_do_not_go_inside() {
    assert!(check_assets(MAX_ASSETS).is_ok());
    let error = check_assets(MAX_ASSETS + 1).expect_err("too large");
    assert_eq!(error.code, Code::BuildAssetsTooLarge.name());
    assert_eq!(error.message, "the assets to embed take 4294967297 bytes, and an executable holds 4294967296");
}
