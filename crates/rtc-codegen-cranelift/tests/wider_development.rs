//! The call of the wrong class throws in a development build.

mod requests;
mod wider;

use rtc_codegen_common::backend::BuildMode;

#[test]
fn a_method_of_another_class_throws_and_does_not_run() {
    assert_eq!(wider::calls(BuildMode::Development), "0 gives throws");
}
