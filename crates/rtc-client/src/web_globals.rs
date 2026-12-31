//! The web classes and functions that a browser already has. The modules of `std/` that implement them are for the
//! server, so what an island imports from there is the global of the browser with the same name.

use rtc_types::web_global;

/// The classes of other modules of `std/` that are globals of a browser too.
const OTHERS: [(&str, &str); 2] = [("rt:ws/websocket.ts", "WebSocket"), ("rt:sse/event_source.ts", "EventSource")];

/// Whether the export `name` of `module` is a global of the browser with that name.
pub(crate) fn is_global(module: &str, name: &str) -> bool {
    web_global(module, name) || OTHERS.contains(&(module, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_browser_has_is_told_from_what_only_rt_has() {
        for (module, name) in [
            ("rt:web/url.ts", "URL"),
            ("rt:web/url.ts", "URLSearchParams"),
            ("rt:web/global_fetch.ts", "fetch"),
            ("rt:web/base64.ts", "atob"),
            ("rt:web/crypto.ts", "crypto"),
            ("rt:web/performance.ts", "performance"),
            ("rt:ws/websocket.ts", "WebSocket"),
        ] {
            assert!(is_global(module, name), "{name} of {module}");
        }
        for (module, name) in [
            ("rt:web/blob.ts", "joined"),
            ("rt:web/url.ts", "Blob"),
            // The browser has it without a name.
            ("rt:web/readable.ts", "ReadableStreamAsyncIterator"),
            ("rt:lang/iterator.ts", "Iterator"),
            ("main.ts", "URL"),
        ] {
            assert!(!is_global(module, name), "{name} of {module}");
        }
    }
}
