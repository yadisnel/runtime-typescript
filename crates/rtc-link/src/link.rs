//! The options of the link (`contracts/link-command.md`) and the build id (FR-001, FR-003, FR-010).

use std::ffi::OsString;
use std::path::Path;

use rt_names::Target;

use crate::inputs::{Input, Kind, Libc, loader};

/// The length of a build id, the one of the SHA-1 other linkers write.
pub const BUILD_ID_LEN: usize = 20;

/// The options of every link.
const COMMON: [&str; 9] =
    ["-z", "relro", "-z", "now", "-z", "noexecstack", "--gc-sections", "--eh-frame-hdr", "--no-undefined"];

/// The options for a C library, without the output and the inputs.
fn options(target: Target, libc: Libc) -> Vec<&'static str> {
    let kind: &[&str] = match libc {
        Libc::Musl => &["-static", "-pie", "--no-dynamic-linker"],
        Libc::Gnu => &["-pie", "--dynamic-linker", loader(target)],
    };
    [kind, &COMMON].concat()
}

/// The arguments of the link that writes `output`.
#[must_use]
pub fn arguments(
    target: Target,
    libc: Libc,
    inputs: &[Input],
    build_id: [u8; BUILD_ID_LEN],
    output: &Path,
) -> Vec<OsString> {
    let options = options(target, libc).into_iter().map(OsString::from);
    let id = OsString::from(format!("--build-id=0x{}", crate::hex(&build_id)));
    let inputs = inputs.iter().map(|input| input.path.clone().into_os_string());
    options.chain([id, "-o".into(), output.into()]).chain(inputs).collect()
}

/// The build id: a hash of the options and of the bytes of each input, in order. It does not depend on where the files
/// are, and it is known before the link, so the manifest inside the executable can say it.
///
/// `sections` are the contents rt adds, whose object does not exist yet because it holds the manifest.
///
/// # Errors
///
/// The error of an input that cannot be read, with its path.
pub fn build_id(
    target: Target,
    libc: Libc,
    inputs: &[Input],
    sections: &[&[u8]],
) -> std::io::Result<[u8; BUILD_ID_LEN]> {
    let mut parts = blake3_of(options(target, libc).join(" ").as_bytes());
    for input in inputs {
        let bytes = std::fs::read(&input.path)
            .map_err(|error| std::io::Error::new(error.kind(), format!("{}: {error}", input.path.display())))?;
        parts.push(match input.kind {
            Kind::Object => 0,
            Kind::Archive => 1,
            Kind::Crt => 2,
            Kind::Shared => 3,
        });
        parts.extend(blake3_of(&bytes));
    }
    for section in sections {
        parts.extend(blake3_of(section));
    }
    let mut id = [0; BUILD_ID_LEN];
    id.copy_from_slice(&rt_blake3::hash(&parts)[..BUILD_ID_LEN]);
    Ok(id)
}

fn blake3_of(bytes: &[u8]) -> Vec<u8> {
    rt_blake3::hash(bytes).to_vec()
}
