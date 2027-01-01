//! The web standards that `std/web/` has in TypeScript, and the names with which a program uses them.

use std::collections::{BTreeSet, HashSet};
use std::sync::OnceLock;

use crate::lang::exported_names;

const ABORT: &str = "rt:web/abort.ts";
const BASE64: &str = "rt:web/base64.ts";
const BLOB: &str = "rt:web/blob.ts";
const COMPRESSION: &str = "rt:web/compression.ts";
const CRYPTO: &str = "rt:web/crypto.ts";
const CRYPTO_KEY: &str = "rt:web/crypto_key.ts";
const ENCODING: &str = "rt:web/encoding.ts";
const EVENTS: &str = "rt:web/events.ts";
const GLOBAL_FETCH: &str = "rt:web/global_fetch.ts";
const HEADERS: &str = "rt:web/headers.ts";
const PERFORMANCE: &str = "rt:web/performance.ts";
const READABLE: &str = "rt:web/readable.ts";
const READABLE_BYTES: &str = "rt:web/readable_bytes.ts";
const REQUEST: &str = "rt:web/request.ts";
const RESPONSE: &str = "rt:web/response.ts";
const SCRAPE: &str = "rt:web/scrape.ts";
const SERVE: &str = "rt:web/serve.ts";
const SOCKET_EVENTS: &str = "rt:web/socket_events.ts";
const STRATEGIES: &str = "rt:web/strategies.ts";
const SUBTLE: &str = "rt:web/subtle.ts";
const TRANSFORM: &str = "rt:web/transform.ts";
const URLS: &str = "rt:web/url.ts";
const WRITABLE: &str = "rt:web/writable.ts";
const ITERATORS: &str = "rt:lang/iterator.ts";

/// The name and the text of each module. A program gets those of the names that it writes, and what they import.
pub(crate) const MODULES: [(&str, &str); 79] = [
    ("rt:web/abort.ts", include_str!("../../../std/web/abort.ts")),
    ("rt:web/arriving.ts", include_str!("../../../std/web/arriving.ts")),
    ("rt:web/base64.ts", include_str!("../../../std/web/base64.ts")),
    ("rt:web/base_path.ts", include_str!("../../../std/web/base_path.ts")),
    ("rt:web/beacons.ts", include_str!("../../../std/web/beacons.ts")),
    ("rt:web/blob.ts", include_str!("../../../std/web/blob.ts")),
    ("rt:web/body.ts", include_str!("../../../std/web/body.ts")),
    ("rt:web/call_bytes.ts", include_str!("../../../std/web/call_bytes.ts")),
    ("rt:web/clock.ts", include_str!("../../../std/web/clock.ts")),
    ("rt:web/coding.ts", include_str!("../../../std/web/coding.ts")),
    ("rt:web/compression.ts", include_str!("../../../std/web/compression.ts")),
    ("rt:web/context.ts", include_str!("../../../std/web/context.ts")),
    ("rt:web/cookies.ts", include_str!("../../../std/web/cookies.ts")),
    ("rt:web/data_url.ts", include_str!("../../../std/web/data_url.ts")),
    ("rt:web/dom_exception.ts", include_str!("../../../std/web/dom_exception.ts")),
    ("rt:web/drafts.ts", include_str!("../../../std/web/drafts.ts")),
    ("rt:web/encoding.ts", include_str!("../../../std/web/encoding.ts")),
    ("rt:web/events.ts", include_str!("../../../std/web/events.ts")),
    ("rt:web/fetch.ts", include_str!("../../../std/web/fetch.ts")),
    ("rt:web/form_limits.ts", include_str!("../../../std/web/form_limits.ts")),
    ("rt:web/form_reader.ts", include_str!("../../../std/web/form_reader.ts")),
    ("rt:web/formdata.ts", include_str!("../../../std/web/formdata.ts")),
    ("rt:web/fs_error.ts", include_str!("../../../std/web/fs_error.ts")),
    (GLOBAL_FETCH, include_str!("../../../std/web/global_fetch.ts")),
    ("rt:web/headers.ts", include_str!("../../../std/web/headers.ts")),
    ("rt:web/http_error.ts", include_str!("../../../std/web/http_error.ts")),
    ("rt:web/left.ts", include_str!("../../../std/web/left.ts")),
    ("rt:web/native.ts", include_str!("../../../std/web/native.ts")),
    ("rt:web/network.ts", include_str!("../../../std/web/network.ts")),
    ("rt:web/network_call.ts", include_str!("../../../std/web/network_call.ts")),
    ("rt:web/no_request.ts", include_str!("../../../std/web/no_request.ts")),
    ("rt:web/outbound.ts", include_str!("../../../std/web/outbound.ts")),
    ("rt:web/performance.ts", include_str!("../../../std/web/performance.ts")),
    ("rt:web/pipe.ts", include_str!("../../../std/web/pipe.ts")),
    ("rt:web/readable.ts", include_str!("../../../std/web/readable.ts")),
    ("rt:web/readable_bytes.ts", include_str!("../../../std/web/readable_bytes.ts")),
    ("rt:web/readable_controller.ts", include_str!("../../../std/web/readable_controller.ts")),
    ("rt:web/readable_default.ts", include_str!("../../../std/web/readable_default.ts")),
    ("rt:web/received_body.ts", include_str!("../../../std/web/received_body.ts")),
    ("rt:web/replaced.ts", include_str!("../../../std/web/replaced.ts")),
    ("rt:web/request.ts", include_str!("../../../std/web/request.ts")),
    ("rt:web/request_log.ts", include_str!("../../../std/web/request_log.ts")),
    ("rt:web/request_timeout.ts", include_str!("../../../std/web/request_timeout.ts")),
    ("rt:web/response.ts", include_str!("../../../std/web/response.ts")),
    ("rt:web/router.ts", include_str!("../../../std/web/router.ts")),
    ("rt:web/security.ts", include_str!("../../../std/web/security.ts")),
    ("rt:web/serve.ts", include_str!("../../../std/web/serve.ts")),
    ("rt:web/served.ts", include_str!("../../../std/web/served.ts")),
    ("rt:web/servers.ts", include_str!("../../../std/web/servers.ts")),
    ("rt:web/strategies.ts", include_str!("../../../std/web/strategies.ts")),
    ("rt:web/stream_parts.ts", include_str!("../../../std/web/stream_parts.ts")),
    ("rt:web/tee.ts", include_str!("../../../std/web/tee.ts")),
    ("rt:web/transform.ts", include_str!("../../../std/web/transform.ts")),
    ("rt:web/unattended.ts", include_str!("../../../std/web/unattended.ts")),
    ("rt:web/upload.ts", include_str!("../../../std/web/upload.ts")),
    ("rt:web/url.ts", include_str!("../../../std/web/url.ts")),
    ("rt:web/under_base.ts", include_str!("../../../std/web/under_base.ts")),
    ("rt:web/url_pattern.ts", include_str!("../../../std/web/url_pattern.ts")),
    ("rt:web/user_agent.ts", include_str!("../../../std/web/user_agent.ts")),
    ("rt:web/writable.ts", include_str!("../../../std/web/writable.ts")),
    ("rt:web/cors.ts", include_str!("../../../std/web/cors.ts")),
    ("rt:web/middleware.ts", include_str!("../../../std/web/middleware.ts")),
    ("rt:web/insights.ts", include_str!("../../../std/web/insights.ts")),
    ("rt:web/problem.ts", include_str!("../../../std/web/problem.ts")),
    (SCRAPE, include_str!("../../../std/web/scrape.ts")),
    ("rt:web/socket_events.ts", include_str!("../../../std/web/socket_events.ts")),
    ("rt:web/texts.ts", include_str!("../../../std/web/texts.ts")),
    ("rt:web/traced.ts", include_str!("../../../std/web/traced.ts")),
    ("rt:web/validated.ts", include_str!("../../../std/web/validated.ts")),
    ("rt:web/validation_custom.ts", include_str!("../../../std/web/validation_custom.ts")),
    ("rt:web/validation_en.ts", include_str!("../../../std/web/validation_en.ts")),
    ("rt:web/validation_errors.ts", include_str!("../../../std/web/validation_errors.ts")),
    ("rt:web/validation_es.ts", include_str!("../../../std/web/validation_es.ts")),
    ("rt:web/validation_messages.ts", include_str!("../../../std/web/validation_messages.ts")),
    ("rt:web/crypto.ts", include_str!("../../../std/web/crypto.ts")),
    ("rt:web/crypto_call.ts", include_str!("../../../std/web/crypto_call.ts")),
    ("rt:web/crypto_format.ts", include_str!("../../../std/web/crypto_format.ts")),
    ("rt:web/crypto_key.ts", include_str!("../../../std/web/crypto_key.ts")),
    ("rt:web/subtle.ts", include_str!("../../../std/web/subtle.ts")),
];

/// The name of each interface, that of its class, and the module that declares it.
pub(crate) const CLASSES: [(&str, &str, &str); 47] = [
    ("Event", "Event", EVENTS),
    ("CustomEvent", "CustomEvent", EVENTS),
    ("EventTarget", "EventTarget", EVENTS),
    ("MessageEvent", "MessageEvent", SOCKET_EVENTS),
    ("CloseEvent", "CloseEvent", SOCKET_EVENTS),
    ("AbortSignal", "AbortSignal", ABORT),
    ("AbortController", "AbortController", ABORT),
    ("DOMException", "DOMException", "rt:web/dom_exception.ts"),
    ("URL", "URL", URLS),
    ("URLPattern", "URLPattern", "rt:web/url_pattern.ts"),
    ("Performance", "Performance", PERFORMANCE),
    ("PerformanceEntry", "PerformanceEntry", PERFORMANCE),
    ("PerformanceMark", "PerformanceMark", PERFORMANCE),
    ("PerformanceMeasure", "PerformanceMeasure", PERFORMANCE),
    ("URLSearchParams", "URLSearchParams", URLS),
    ("URLSearchParamsIterator", "Iterator", ITERATORS),
    ("Headers", "Headers", HEADERS),
    ("HeadersIterator", "Iterator", ITERATORS),
    ("Request", "Request", REQUEST),
    ("Response", "Response", RESPONSE),
    ("Blob", "Blob", BLOB),
    ("File", "File", BLOB),
    ("FormData", "FormData", "rt:web/formdata.ts"),
    ("FormDataIterator", "Iterator", ITERATORS),
    ("TextEncoder", "TextEncoder", ENCODING),
    ("TextDecoder", "TextDecoder", ENCODING),
    ("TextEncoderStream", "TextEncoderStream", ENCODING),
    ("TextDecoderStream", "TextDecoderStream", ENCODING),
    ("CompressionStream", "CompressionStream", COMPRESSION),
    ("DecompressionStream", "DecompressionStream", COMPRESSION),
    ("ReadableStream", "ReadableStream", READABLE),
    ("ReadableStreamDefaultReader", "ReadableStreamDefaultReader", READABLE),
    ("ReadableStreamBYOBReader", "ReadableStreamBYOBReader", READABLE),
    ("ReadableStreamAsyncIterator", "ReadableStreamAsyncIterator", READABLE),
    ("ReadableStreamDefaultController", "ReadableStreamDefaultController", "rt:web/readable_default.ts"),
    ("ReadableByteStreamController", "ReadableByteStreamController", READABLE_BYTES),
    ("ReadableStreamBYOBRequest", "ReadableStreamBYOBRequest", READABLE_BYTES),
    ("WritableStream", "WritableStream", WRITABLE),
    ("WritableStreamDefaultWriter", "WritableStreamDefaultWriter", WRITABLE),
    ("WritableStreamDefaultController", "WritableStreamDefaultController", WRITABLE),
    ("TransformStream", "TransformStream", TRANSFORM),
    ("TransformStreamDefaultController", "TransformStreamDefaultController", TRANSFORM),
    ("ByteLengthQueuingStrategy", "ByteLengthQueuingStrategy", STRATEGIES),
    ("CountQueuingStrategy", "CountQueuingStrategy", STRATEGIES),
    ("Crypto", "Crypto", CRYPTO),
    ("CryptoKey", "CryptoKey", CRYPTO_KEY),
    ("SubtleCrypto", "SubtleCrypto", SUBTLE),
];

/// The modules whose functions are of the global scope.
const FUNCTIONS: [&str; 2] = [BASE64, GLOBAL_FETCH];

/// The names of the global scope that are an object, and the module that exports it.
pub(crate) const OBJECTS: [(&str, &str); 2] = [("crypto", CRYPTO), ("performance", PERFORMANCE)];

/// Whether the export `name` of `module` is a web standard that has the same name in the global scope.
#[must_use]
pub fn web_global(module: &str, name: &str) -> bool {
    // The browser has the class of these iterators without a name.
    const UNNAMED: &str = "ReadableStreamAsyncIterator";
    let is_class = |&(interface, class, of): &(&str, &str, &str)| (interface, class, of) == (name, name, module);
    let has_function = || {
        let of = FUNCTIONS.into_iter().find(|known| *known == module);
        of.is_some_and(|module| exported_names(text_of(module)).any(|known| known == name))
    };
    name != UNNAMED && CLASSES.iter().any(is_class) || OBJECTS.contains(&(name, module)) || has_function()
}

/// Whether the functions of `module` are of the global scope.
pub(crate) fn has_functions(module: &str) -> bool {
    FUNCTIONS.contains(&module)
}

/// What an application has: the server, the router, and the classes that they name without an import.
const APPLICATION: [&str; 8] =
    [SERVE, "rt:web/context.ts", "rt:web/middleware.ts", "rt:web/router.ts", HEADERS, REQUEST, RESPONSE, URLS];

/// The names that a program may write for a module to join it.
pub(crate) fn names() -> &'static HashSet<&'static str> {
    static NAMES: OnceLock<HashSet<&str>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let functions = FUNCTIONS.into_iter().flat_map(|module| exported_names(text_of(module)));
        let classes = CLASSES.iter().map(|(interface, ..)| *interface);
        classes.chain(functions).chain(OBJECTS.iter().map(|(name, _)| *name)).collect()
    })
}

/// The modules for a program where `is_written` tells of each name whether it writes it, and that has a router or not.
pub(crate) fn written(is_written: impl Fn(&str) -> bool, has_router: bool) -> BTreeSet<&'static str> {
    let classes = CLASSES.iter().filter(|(interface, ..)| is_written(interface)).map(|(.., module)| *module);
    let functions = FUNCTIONS.into_iter().filter(|module| exported_names(text_of(module)).any(&is_written));
    let objects = OBJECTS.iter().filter(|(name, _)| is_written(name)).map(|(_, module)| *module);
    let mut waiting: Vec<&str> = classes.chain(functions).chain(objects).collect();
    // A program that answers requests is an application.
    if has_router || waiting.contains(&RESPONSE) {
        waiting.extend(APPLICATION);
    }
    let mut found = BTreeSet::new();
    while let Some(module) = waiting.pop() {
        if found.insert(module) {
            waiting.extend(imports(text_of(module)));
        }
    }
    found
}

fn text_of(module: &str) -> &'static str {
    MODULES.iter().find(|(name, _)| *name == module).map_or("", |(_, text)| text)
}

/// The modules of this folder that the module with this text imports.
fn imports(text: &'static str) -> impl Iterator<Item = &'static str> {
    let names = text.split("from \"./").skip(1).filter_map(|rest| rest.split_once('"')).map(|(name, _)| name);
    names
        .filter_map(|name| MODULES.iter().find(|(module, _)| module.rsplit('/').next() == Some(name)))
        .map(|(module, _)| *module)
}

#[cfg(test)]
mod tests {
    use super::{MODULES, imports};

    /// A program that names `fetch` and imports nothing gets its modules from the list alone.
    #[test]
    fn every_import_of_a_module_is_in_the_list() {
        for (module, text) in MODULES {
            let written = text.matches("from \"./").count();
            assert_eq!(imports(text).count(), written, "{module} imports a module that is not in the list");
        }
    }
}
