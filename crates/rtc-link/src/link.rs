//! The link (`contracts/link-command.md`): its options, its build id and the call of `rt-link` (FR-001, FR-003, FR-010).

use std::ffi::OsString;
use std::io;
use std::path::Path;

use rt_link::Debug;
use rt_names::{NATIVE_PREFIX, Target};
use rtc_diag::{Code, Diagnostic};

use crate::inputs::{Input, Kind, Libc, Reason, loader};
use crate::manifest::Manifest;
use crate::sections::Sections;

/// The length of a build id, the one of the SHA-1 other linkers write.
pub const BUILD_ID_LEN: usize = 20;

/// The hash that names a build.
pub type BuildId = [u8; BUILD_ID_LEN];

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

/// A link with its files read.
#[derive(Debug)]
pub struct Link<'a> {
    manifest: &'a Manifest,
    sections: Sections<'a>,
    /// The bytes of each file; none for the object with the sections of rt, which holds the build id.
    files: Vec<(Input, Option<Vec<u8>>)>,
}

/// What a link gives.
#[derive(Clone, Debug)]
pub struct Linked {
    /// The executable.
    pub executable: Vec<u8>,
    /// The symbols and the debugging information, with [`Debug::Split`].
    pub debug: Option<Vec<u8>>,
    /// The text of the manifest inside the executable.
    pub manifest: String,
    /// What takes the room of the executable.
    pub sizes: rt_link::Sizes,
}

impl<'a> Link<'a> {
    /// Reads the files of [`crate::inputs::inputs`] for the target and the C library of `manifest`.
    ///
    /// # Errors
    ///
    /// The error of an input that cannot be read, with its path.
    pub fn read(inputs: Vec<Input>, manifest: &'a Manifest, sections: Sections<'a>) -> io::Result<Self> {
        let read = |input: Input| {
            if input.reason == Reason::Sections {
                return Ok((input, None));
            }
            let bytes = std::fs::read(&input.path)
                .map_err(|error| io::Error::new(error.kind(), format!("{}: {error}", input.path.display())))?;
            Ok((input, Some(bytes)))
        };
        let files = inputs.into_iter().map(read).collect::<io::Result<_>>()?;
        Ok(Self { manifest, sections, files })
    }

    /// The build id: a hash of the options, of the bytes of each input in order, of the sections and of the manifest. It
    /// does not depend on where the files are, and it is known before the link, so the manifest inside the executable can
    /// say it.
    #[must_use]
    pub fn build_id(&self) -> BuildId {
        let mut parts = blake3_of(options(self.manifest.target, self.manifest.libc).join(" ").as_bytes());
        for (input, bytes) in &self.files {
            let Some(bytes) = bytes else { continue };
            parts.push(match input.kind {
                Kind::Object => 0,
                Kind::Archive => 1,
                Kind::Crt => 2,
                Kind::Shared => 3,
            });
            parts.extend(blake3_of(bytes));
        }
        let manifest = self.manifest.json([0; BUILD_ID_LEN]);
        for section in self.sections.parts().into_iter().chain([manifest.as_bytes()]) {
            parts.extend(blake3_of(section));
        }
        let mut id = [0; BUILD_ID_LEN];
        id.copy_from_slice(&rt_blake3::hash(&parts)[..BUILD_ID_LEN]);
        id
    }

    /// The link as a command line that writes `output`, for `rt build --verbose`.
    #[must_use]
    pub fn arguments(&self, output: &Path) -> Vec<OsString> {
        let options = options(self.manifest.target, self.manifest.libc).into_iter().map(OsString::from);
        let id = OsString::from(format!("--build-id=0x{}", crate::hex(&self.build_id())));
        let inputs = self.files.iter().map(|(input, _)| input.path.clone().into_os_string());
        options.chain([id, "-o".into(), output.into()]).chain(inputs).collect()
    }

    /// Links the program.
    ///
    /// # Errors
    ///
    /// A `build::link` for each problem that the linker finds.
    pub fn run(&self, debug: Debug<'_>) -> Result<Linked, Vec<Diagnostic>> {
        let target = self.manifest.target;
        let build_id = self.build_id();
        let manifest = self.manifest.json(build_id);
        let sections = self.sections.object(target, &manifest);
        let names: Vec<String> = self.files.iter().map(|(input, _)| input.path.display().to_string()).collect();
        let inputs: Vec<rt_link::Input<'_>> = names
            .iter()
            .zip(&self.files)
            .map(|(name, (input, bytes))| rt_link::Input {
                name,
                data: bytes.as_ref().unwrap_or(&sections),
                exports: (input.reason == Reason::Ffi).then_some(NATIVE_PREFIX),
            })
            .collect();
        let interpreter = (self.manifest.libc == Libc::Gnu).then(|| loader(target));
        let options = rt_link::Options { interpreter, build_id: &build_id, debug };
        match rt_link::link(&options, &inputs) {
            Ok(rt_link::Output { executable, debug, sizes }) => Ok(Linked { executable, debug, manifest, sizes }),
            Err(error) => Err(error.to_string().lines().map(|line| Code::BuildLink.diagnostic(line)).collect()),
        }
    }
}

fn blake3_of(bytes: &[u8]) -> Vec<u8> {
    rt_blake3::hash(bytes).to_vec()
}
