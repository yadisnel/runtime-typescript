//! The state that the cores of a program would share.

use rtc_ffi::statics::{Shared, shared, unsafes};

fn found(source: &str) -> Vec<(String, usize, &'static str)> {
    shared(source).into_iter().map(|Shared { name, line, what }| (name, line, what)).collect()
}

#[test]
fn a_static_that_changes_or_has_a_lock_is_shared() {
    let source = "static mut COUNT: u32 = 0;\n\npub static CACHE: std::sync::Mutex<Vec<u8>> = Mutex::new(Vec::new());\n\
                  static ALL: OnceLock<RwLock<u8>> = OnceLock::new();";
    let wanted = [("COUNT", 1, "static mut"), ("CACHE", 3, "Mutex"), ("ALL", 4, "RwLock")];
    assert_eq!(found(source), wanted.map(|(name, line, what)| (name.to_owned(), line, what)));
}

#[test]
fn a_static_of_a_macro_has_its_own_name() {
    let source = "lazy_static! {\n    static ref CACHE: Mutex<u8> = Mutex::new(0);\n}";
    assert_eq!(found(source), [("CACHE".to_owned(), 2, "Mutex")]);
}

#[test]
fn a_constant_a_lifetime_and_a_lock_of_a_value_are_not() {
    let source = "static NAME: &'static str = \"a\";\nfn a(b: &'static mut u8) { let c: Mutex<u8> = Mutex::new(*b); }\n\
                  static ONE: Kind = Kind { lock: Mutex::KIND };";
    assert_eq!(found(source), []);
}

#[test]
fn a_comment_a_text_and_a_character_are_no_code() {
    let source = "// static mut A: u8 = 0;\n/* /* static mut */ static mut B: u8 */\nlet c = \"static mut C \\\" static mut\";\n\
                  let d = r#\"static mut D \" \"#; let e = ('\"', '\\'', 'x');\nstatic mut E: u8 = b'\"';";
    assert_eq!(found(source), [("E".to_owned(), 5, "static mut")]);
}

#[test]
fn a_file_cut_short_ends() {
    for cut in ["/* a", "\"a\\", "r#\"a", "'\\", "static", "é"] {
        assert_eq!(found(cut), [], "{cut}");
    }
    assert_eq!(found("static mut"), [(String::new(), 1, "static mut")]);
}

#[test]
fn the_unsafe_code_is_counted() {
    let source =
        "// unsafe\nunsafe fn a() {}\nfn b() { unsafe { a() } }\nconst C: &str = \"unsafe\";\n#![deny(unsafe_code)]";
    assert_eq!(unsafes(source), 2);
}
