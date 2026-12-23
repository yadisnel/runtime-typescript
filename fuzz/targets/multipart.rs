//! crates: rt-std-web
//! The parts of a form (021 FR-008): any body gives parts or a problem, and a form written with the parts that it gave
//! gives them again.

use rt_std_web::multipart::{Limits, Part, parse};

const LIMITS: Limits = Limits { parts: 8, files: 4, part_bytes: 1 << 10 };

fn escaped(name: &str) -> String {
    name.replace('\n', "%0A").replace('\r', "%0D").replace('"', "%22")
}

fn written(parts: &[Part<'_>]) -> Vec<u8> {
    let mut out = Vec::new();
    for part in parts {
        out.extend(format!("--b\r\nContent-Disposition: form-data; name=\"{}\"", escaped(&part.name)).bytes());
        if let Some(filename) = &part.filename {
            out.extend(format!("; filename=\"{}\"", escaped(filename)).bytes());
        }
        if let Some(kind) = &part.content_type {
            out.extend(format!("\r\nContent-Type: {kind}").bytes());
        }
        out.extend(b"\r\n\r\n");
        out.extend(part.body);
        out.extend(b"\r\n");
    }
    out.extend(b"--b--");
    out
}

pub fn fuzz(data: &[u8]) {
    let Ok(parts) = parse(data, "b", LIMITS) else { return };
    assert!(parts.len() <= LIMITS.parts);
    // A name that ends with a backslash would escape the quote after it.
    let is_plain = |name: &String| !name.ends_with('\\');
    // A name grows when it is written, and the headers of a part have their own limit.
    let is_short = data.len() <= 1 << 10;
    if is_short && parts.iter().all(|part| is_plain(&part.name) && part.filename.as_ref().is_none_or(is_plain)) {
        assert_eq!(parse(&written(&parts), "b", LIMITS).as_ref(), Ok(&parts));
    }
}
