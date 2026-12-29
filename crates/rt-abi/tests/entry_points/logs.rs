//! What `configureLog` changes for the entries that the runtime writes itself (010 T065).

use rt_abi::entry::rt_string_from_utf8;
use rt_abi::log_entry::{rt_log_change, take_changes};

use crate::common::Core;

/// The region of the strings.
const HEAP: u8 = 0;

fn change(options: &str) {
    // SAFETY: the bytes of a text, and a live string.
    unsafe { rt_log_change(rt_string_from_utf8(options.as_ptr(), options.len(), HEAP)) };
}

#[test]
fn the_changes_of_the_log_wait_for_who_takes_them() {
    let _core = Core::start();
    assert_eq!(take_changes(), None);
    change("format=pretty\nlevel=warn");
    change("level=info");
    assert_eq!(take_changes().as_deref(), Some("format=pretty\nlevel=warn\nlevel=info\n"), "the later one wins");
    assert_eq!(take_changes(), None, "they are given once");
}
