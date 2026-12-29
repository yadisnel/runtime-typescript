//! crates: rt-std-http, rt-http-proto
//!
//! The rules of the paths before the program (033 FR-013): whatever the target is, no rule whose destination is a path
//! sends to another host, and the target that the program gets is a path.

use rt_http_proto::http1::Request;
use rt_std_http::routing::Routing;

const RULES: &str = "permanent\u{1f}/a/:path*\u{1f}/:path*\u{1e}\
                     temporary\u{1f}/b/:name\u{1f}/:name/end\u{1e}\
                     rewrite\u{1f}/c/:name/:path*\u{1f}/:path*?name=:name";

pub fn fuzz(data: &[u8]) {
    let Some((first, rest)) = data.split_first() else { return };
    let Ok(path) = std::str::from_utf8(rest) else { return };
    let form = ["", "never", "always"][usize::from(first % 3)];
    let base = if first & 0x80 == 0 { "" } else { "/app" };
    let routing = Routing::of(|key| match key {
        "routing.base_path" => Some(base),
        "routing.trailing_slash" => Some(form),
        _ => Some(RULES),
    });
    let mut request = Request::new("GET", &format!("{base}/{path}"));
    let Some(answer) = routing.apply(&mut request) else {
        assert!(request.target.starts_with('/'), "{:?}", request.target);
        return;
    };
    for (_, location) in answer.headers.iter().filter(|(name, _)| name == "Location") {
        let is_own = location.starts_with('/') && !location.starts_with("//") && !location.starts_with("/\\");
        assert!(is_own, "{location:?}");
    }
}
