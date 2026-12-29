//! crates: rt-abi, rtc-analysis, rtc-codegen-common, rtc-codegen-cranelift, rtc-codegen-harness, rtc-ir, rtc-lower, rtc-resolve, rtc-types
//! `Set-Cookie` of `rt:http` (034 FR-005): `fuzz/programs/set_cookie.ts`, compiled once in the process, gives any line to a
//! `CookieJar`, which keeps one cookie at most, of the host that sent it, and the same one after `toJSON` and `fromJSON`.

#[path = "../programs/compiled.rs"]
mod compiled;

use compiled::compiled;
use rtc_codegen_harness::Program;

const PROGRAM: &str = include_str!("../programs/set_cookie.ts");
const HOST: &str = "www.shop.example";
const LONGEST: usize = 4096;

thread_local! {
    /// The process has one program, on the thread that fuzzes.
    static COMPILED: Program = compiled(PROGRAM);
}

/// Compiles the program, which is no time of an input.
pub fn prepare() {
    COMPILED.with(|_| ());
}

/// Reads the input as a line. The first byte chooses the path of the URL.
pub fn fuzz(data: &[u8]) {
    let Some((first, rest)) = data.split_first() else { return };
    let url = format!("https://{HOST}{}", ["/", "/a/b", "/a/"][usize::from(*first) % 3]);
    let line = String::from_utf8_lossy(rest);
    let kept = COMPILED.with(|program| program.call_with("fuzz", [&url, &line]));
    if kept.is_empty() {
        return;
    }
    let parts: Vec<&str> = kept.split('\u{1}').collect();
    let [name, value, domain, path] = parts[..] else { panic!("{line:?} gives {kept:?}") };
    let units = |text: &str| text.encode_utf16().count();
    assert!(!name.is_empty() && !name.contains(['=', ';']) && !value.contains(';'), "{kept:?}");
    assert!(units(name) + units(value) <= LONGEST);
    assert!(domain == HOST || domain == "shop.example", "{line:?} gives a cookie to {domain:?}");
    assert!(path.starts_with('/'), "{line:?} gives the path {path:?}");
}
