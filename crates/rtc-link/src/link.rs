//! The link (`contracts/link-command.md`): its options, its build id and the call of `rt-link`.

use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::os::unix::fs::FileExt;
use std::path::Path;

use rt_link::{Debug, parallel};
use rt_names::{NATIVE_PREFIX, Target};
use rtc_diag::{Code, Diagnostic};

use crate::inputs::{Input, Kind, Libc, Reason, loader};
use crate::manifest::Manifest;
use crate::sections::Sections;

/// The length of a build id, the one of the SHA-1 other linkers write.
pub const BUILD_ID_LEN: usize = 20;

/// The hash that names a build.
pub type BuildId = [u8; BUILD_ID_LEN];

/// The bytes of a file that a thread reads or hashes each time. The build id depends on it.
const PIECE: usize = 1 << 20;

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
    /// The hash of each file, made of those of its pieces.
    hashes: Vec<Option<[u8; 32]>>,
    threads: usize,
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
    /// Reads the files of [`crate::inputs::inputs`] for the target and the C library of `manifest`. The link
    /// works with up to `threads` threads.
    ///
    /// # Errors
    ///
    /// The error of an input that cannot be read, with its path.
    pub fn read(
        inputs: Vec<Input>,
        manifest: &'a Manifest,
        sections: Sections<'a>,
        threads: usize,
    ) -> io::Result<Self> {
        let mut opened = Vec::with_capacity(inputs.len());
        for input in inputs {
            let file = if input.reason == Reason::Sections { None } else { Some(open(&input.path)?) };
            opened.push((input, file));
        }
        let pieces = opened.iter_mut().filter_map(|(input, file)| {
            let (file, bytes) = file.as_mut()?;
            Some((&*input, &*file, bytes))
        });
        let pieces = pieces.flat_map(|(input, file, bytes)| {
            (0..).step_by(PIECE).zip(bytes.chunks_mut(PIECE)).map(move |(at, piece)| (input, file, at, piece))
        });
        let read = |(input, file, at, piece): (&Input, &File, u64, &mut [u8])| {
            // A piece that was just read is still in the cache of the core.
            file.read_exact_at(piece, at).map(|()| rt_blake3::hash(piece)).map_err(|error| of(&input.path, &error))
        };
        let hashes: Vec<_> = parallel::each(threads, pieces.collect(), read).into_iter().collect::<io::Result<_>>()?;
        let mut hashes = hashes.iter();
        let mut whole = |(_, bytes): &(File, Vec<u8>)| {
            let pieces: Vec<u8> = hashes.by_ref().take(bytes.len().div_ceil(PIECE)).flatten().copied().collect();
            rt_blake3::hash(&pieces)
        };
        let hashes = opened.iter().map(|(_, file)| file.as_ref()).map(|file| file.map(&mut whole)).collect();
        let files = opened.into_iter().map(|(input, file)| (input, file.map(|(_, bytes)| bytes))).collect();
        Ok(Self { manifest, sections, files, hashes, threads })
    }

    /// The build id: a hash of the options, of the bytes of each input in order, of the sections and of the manifest. It
    /// does not depend on where the files are, and it is known before the link, so the manifest inside the executable can
    /// say it.
    #[must_use]
    pub fn build_id(&self) -> BuildId {
        let mut parts = blake3_of(options(self.manifest.target, self.manifest.libc).join(" ").as_bytes());
        for ((input, _), hash) in self.files.iter().zip(&self.hashes) {
            let Some(hash) = hash else { continue };
            parts.push(match input.kind {
                Kind::Object => 0,
                Kind::Archive => 1,
                Kind::Crt => 2,
                Kind::Shared => 3,
            });
            parts.extend(hash);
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
        let options = rt_link::Options { interpreter, build_id: &build_id, debug, threads: self.threads };
        match rt_link::link(&options, &inputs) {
            Ok(rt_link::Output { executable, debug, sizes }) => Ok(Linked { executable, debug, manifest, sizes }),
            Err(error) => Err(error.to_string().lines().map(|line| Code::BuildLink.diagnostic(line)).collect()),
        }
    }
}

/// A file and the room for its bytes.
fn open(path: &Path) -> io::Result<(File, Vec<u8>)> {
    let file = File::open(path).map_err(|error| of(path, &error))?;
    let len = file.metadata().map_err(|error| of(path, &error))?.len();
    let len = usize::try_from(len).map_err(|error| of(path, &io::Error::other(error)))?;
    Ok((file, vec![0; len]))
}

/// The error of a file, with its path.
fn of(path: &Path, error: &io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{}: {error}", path.display()))
}

fn blake3_of(bytes: &[u8]) -> Vec<u8> {
    rt_blake3::hash(bytes).to_vec()
}
