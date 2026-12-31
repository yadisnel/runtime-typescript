//! The types of the files that a program serves, by the extensions of their names.

/// The type of a file whose extension says nothing.
const UNKNOWN: &str = "application/octet-stream";

/// The types by extension, and whether the bytes of each one have something left to compress.
const TYPES: [(&str, &str, bool); 42] = [
    ("aac", "audio/aac", false),
    ("avif", "image/avif", false),
    ("bmp", "image/bmp", true),
    ("css", "text/css; charset=utf-8", true),
    ("csv", "text/csv; charset=utf-8", true),
    ("flac", "audio/flac", false),
    ("gif", "image/gif", false),
    ("gz", "application/gzip", false),
    ("html", "text/html; charset=utf-8", true),
    ("ico", "image/x-icon", true),
    ("jpeg", "image/jpeg", false),
    ("jpg", "image/jpeg", false),
    ("js", "text/javascript; charset=utf-8", true),
    ("json", "application/json", true),
    ("m4a", "audio/mp4", false),
    ("m4v", "video/mp4", false),
    ("map", "application/json", true),
    ("md", "text/markdown; charset=utf-8", true),
    ("mjs", "text/javascript; charset=utf-8", true),
    ("mov", "video/quicktime", false),
    ("mp3", "audio/mpeg", false),
    ("mp4", "video/mp4", false),
    ("oga", "audio/ogg", false),
    ("ogg", "audio/ogg", false),
    ("ogv", "video/ogg", false),
    ("opus", "audio/ogg", false),
    ("otf", "font/otf", true),
    ("pdf", "application/pdf", false),
    ("png", "image/png", false),
    ("svg", "image/svg+xml", true),
    ("ttf", "font/ttf", true),
    ("txt", "text/plain; charset=utf-8", true),
    ("vtt", "text/vtt; charset=utf-8", true),
    ("wasm", "application/wasm", true),
    ("wav", "audio/wav", true),
    ("webm", "video/webm", false),
    ("webmanifest", "application/manifest+json", true),
    ("webp", "image/webp", false),
    ("woff", "font/woff", false),
    ("woff2", "font/woff2", false),
    ("xml", "application/xml", true),
    ("zip", "application/zip", false),
];

/// The value of `Content-Type` for the file `name`, and whether its bytes may get fewer when they are compressed.
#[must_use]
pub fn media_type(name: &str) -> (&'static str, bool) {
    let extension = name.rsplit_once('.').map(|(_, extension)| extension.to_ascii_lowercase()).unwrap_or_default();
    let known = TYPES.iter().find(|(name, ..)| *name == extension);
    known.map_or((UNKNOWN, false), |(_, kind, may_shrink)| (*kind, *may_shrink))
}

#[cfg(test)]
mod tests {
    use super::{UNKNOWN, media_type};

    #[test]
    fn the_extension_says_the_type() {
        assert_eq!(media_type("a.b.PNG"), ("image/png", false));
        assert_eq!(media_type("a/site.css"), ("text/css; charset=utf-8", true));
        // A browser takes the subtitles of a video only with their type.
        assert_eq!(media_type("a.vtt"), ("text/vtt; charset=utf-8", true));
        for name in ["a", "a.", "png", "a.png.none"] {
            assert_eq!(media_type(name), (UNKNOWN, false), "{name}");
        }
    }
}
