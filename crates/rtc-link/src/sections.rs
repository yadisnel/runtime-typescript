//! The sections that rt adds to an executable (FR-004, `contracts/sections.md`).

use rt_names::Target;
use rt_object::write::{Object, SectionKind};
use rt_object::{Architecture, BinaryFormat, Endianness, SectionFlags, elf};
use rtc_diag::{Code, Diagnostic};

/// The most that `.rt_assets` holds: its entries give places with 32 bits.
pub const MAX_ASSETS: u64 = 1 << 32;

/// The first bytes of `.rt_manifest`.
pub const MANIFEST_MAGIC: [u8; 4] = *b"RTMF";
/// The version of the layout of `.rt_manifest`.
pub const MANIFEST_VERSION: u32 = 1;

/// Every section starts at a multiple of this, enough for any table inside.
const ALIGN: u64 = 16;

/// What the sections hold, besides the manifest. An empty one is not in the executable. The program object brings
/// `.rt_types` (012), and 017 makes `.rt_lines` from the fragments of the modules.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sections<'a> {
    /// `.rt_assets` (045), of at most [`MAX_ASSETS`] ([`check_assets`]).
    pub assets: &'a [u8],
    /// `.rt_pages` (043).
    pub pages: &'a [u8],
    /// `.rt_routes` (033).
    pub routes: &'a [u8],
    /// `.rt_fn` (044).
    pub functions: &'a [u8],
    /// `.rt_locales`, the data of the locales (019).
    pub locales: &'a [u8],
    /// `.rt_zones`, the time zones (028).
    pub zones: &'a [u8],
    /// The bill of materials ([`crate::sbom`]).
    pub sbom: &'a str,
    /// The licenses ([`crate::licenses`]).
    pub licenses: &'a str,
}

impl Sections<'_> {
    /// What changes the build id, in a fixed order.
    pub(crate) fn parts(&self) -> [&[u8]; 8] {
        let texts = [self.sbom.as_bytes(), self.licenses.as_bytes()];
        [self.assets, self.pages, self.routes, self.functions, self.locales, self.zones, texts[0], texts[1]]
    }

    /// The object of the link with the sections.
    pub(crate) fn object(&self, target: Target, manifest: &str) -> Vec<u8> {
        let architecture = if target == rt_names::LINUX_X64 { Architecture::X86_64 } else { Architecture::Aarch64 };
        let mut object = Object::new(BinaryFormat::Elf, architecture, Endianness::Little);
        let manifest = container([manifest, self.sbom, self.licenses]);
        for (name, contents) in [
            (".rt_assets", self.assets),
            (".rt_pages", self.pages),
            (".rt_routes", self.routes),
            (".rt_fn", self.functions),
            (".rt_locales", self.locales),
            (".rt_zones", self.zones),
            (".rt_manifest", &manifest),
        ] {
            if contents.is_empty() {
                continue;
            }
            let section = object.add_section(Vec::new(), name.as_bytes().to_vec(), SectionKind::ReadOnlyData);
            object.append_section_data(section, contents, ALIGN);
            // Nothing in the program may refer to a section that only tools read.
            let sh_flags = elf::SectionFlags(elf::SHF_ALLOC.0 | elf::SHF_GNU_RETAIN.0);
            *object.section_flags_mut(section) = SectionFlags::Elf { sh_type: elf::SHT_PROGBITS, sh_flags };
        }
        object.write().expect("an object of sections without symbols or relocations")
    }
}

/// The contents of `.rt_manifest`: the magic, the version, the place and the length of each text, and the texts.
fn container(texts: [&str; 3]) -> Vec<u8> {
    let mut out = MANIFEST_MAGIC.to_vec();
    out.extend(MANIFEST_VERSION.to_le_bytes());
    let mut at = out.len() + texts.len() * 16;
    for text in texts {
        out.extend((at as u64).to_le_bytes());
        out.extend((text.len() as u64).to_le_bytes());
        at += text.len();
    }
    out.extend(texts.concat().bytes());
    out
}

/// Whether assets of `size` bytes in all fit inside the executable.
///
/// # Errors
///
/// `build::assets-too-large`.
pub fn check_assets(size: u64) -> Result<(), Box<Diagnostic>> {
    if size <= MAX_ASSETS {
        return Ok(());
    }
    let message = format!("the assets to embed take {size} bytes, and an executable holds {MAX_ASSETS}");
    Err(Box::new(Code::BuildAssetsTooLarge.diagnostic(message)))
}
