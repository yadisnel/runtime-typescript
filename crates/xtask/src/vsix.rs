//! `cargo xtask vsix`: packs the extension of `editors/vscode` as the archive VS Code installs (064 FR-005). A `.vsix`
//! is a ZIP with the files of the extension, a manifest of the package and the types of its files.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::check_deps::{EXTENSION_DIR, files, needs_npm};
use crate::{ctx, json};

/// The type of each extension of a file the package may have.
const TYPES: [(&str, &str); 5] = [
    ("js", "application/javascript"),
    ("json", "application/json"),
    ("md", "text/markdown"),
    ("txt", "text/plain"),
    ("vsixmanifest", "text/xml"),
];

/// Packs the extension, whose version is that of rt, and gives the path of the package.
///
/// # Errors
///
/// When the extension needs npm, its manifest lacks a field or has another version, or a file cannot be read or written.
pub fn pack(root: &Path, version: &str) -> Result<PathBuf, String> {
    let folder = root.join(EXTENSION_DIR);
    let read = |path: &Path| ctx(std::fs::read(path), path.display());
    let mut packed = vec![("extension/LICENSE.txt".to_owned(), read(&root.join("LICENSE"))?)];
    for path in ctx(files(&folder), EXTENSION_DIR)? {
        let name = path.strip_prefix(&folder).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
        if name.starts_with('.') || name == "CLAUDE.md" {
            continue;
        }
        let bytes = read(&path)?;
        if needs_npm(&name, &String::from_utf8_lossy(&bytes)) {
            return Err(format!("{EXTENSION_DIR}/{name} needs a package of npm (D-033)"));
        }
        packed.push((format!("extension/{name}"), bytes));
    }
    packed.sort();
    let manifest = read(&folder.join("package.json"))?;
    let manifest = package(&json::parse(&String::from_utf8_lossy(&manifest))?, version)?;
    packed.insert(0, ("extension.vsixmanifest".to_owned(), manifest.into_bytes()));
    packed.insert(0, ("[Content_Types].xml".to_owned(), content_types().into_bytes()));
    let to = root.join("target/vsix");
    ctx(std::fs::create_dir_all(&to), to.display())?;
    let to = to.join(format!("rt-{version}.vsix"));
    ctx(std::fs::write(&to, zip(&packed)?), to.display())?;
    Ok(to)
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The manifest of the package, from that of the extension.
fn package(manifest: &json::Value, version: &str) -> Result<String, String> {
    let field = |of: &json::Value, name: &str| {
        let value = of.get(name).and_then(json::Value::as_str).map(escaped);
        value.ok_or_else(|| format!("{EXTENSION_DIR}/package.json has no `{name}`"))
    };
    let (own, name) = (field(manifest, "version")?, field(manifest, "name")?);
    if own != version {
        return Err(format!("{EXTENSION_DIR}/package.json has the version {own}, and rt is {version}"));
    }
    let publisher = field(manifest, "publisher")?;
    let (title, description) = (field(manifest, "displayName")?, field(manifest, "description")?);
    let engine = field(manifest.get("engines").unwrap_or(&json::Value::Null), "vscode")?;
    Ok(format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011">
  <Metadata>
    <Identity Language="en-US" Id="{name}" Version="{version}" Publisher="{publisher}"/>
    <DisplayName>{title}</DisplayName>
    <Description xml:space="preserve">{description}</Description>
    <Properties>
      <Property Id="Microsoft.VisualStudio.Code.Engine" Value="{engine}"/>
      <Property Id="Microsoft.VisualStudio.Code.ExtensionKind" Value="workspace"/>
      <Property Id="Microsoft.VisualStudio.Code.ExecutesCode" Value="true"/>
    </Properties>
    <License>extension/LICENSE.txt</License>
  </Metadata>
  <Installation>
    <InstallationTarget Id="Microsoft.VisualStudio.Code"/>
  </Installation>
  <Dependencies/>
  <Assets>
    <Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true"/>
    <Asset Type="Microsoft.VisualStudio.Services.Content.License" Path="extension/LICENSE.txt" Addressable="true"/>
  </Assets>
</PackageManifest>
"#
    ))
}

fn content_types() -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
         <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\n",
    );
    for (extension, kind) in TYPES {
        let _ = writeln!(out, "  <Default Extension=\".{extension}\" ContentType=\"{kind}\"/>");
    }
    out + "</Types>\n"
}

/// 1 January 1980, the first day a ZIP can say: the same files give the same bytes whenever they are packed.
const DATE: u16 = 1 << 5 | 1;
/// The version of the format that a reader needs, 2.0, and the bit that says that names are UTF-8.
const NEEDED: u16 = 20;
const UTF8: u16 = 1 << 11;

/// A ZIP with the files as they are, without compression.
fn zip(files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let (mut out, mut directory) = (Vec::new(), Vec::new());
    let size = |n: usize| ctx(u32::try_from(n), "the package is too large");
    for (name, bytes) in files {
        let at = size(out.len())?;
        let (length, name_length) = (size(bytes.len())?, ctx(u16::try_from(name.len()), name)?);
        // What the entry and the directory have in common, from the version needed to the length of the extra field.
        let mut common: Vec<u8> = [NEEDED, UTF8, 0, 0, DATE].iter().flat_map(|field| field.to_le_bytes()).collect();
        common.extend([rt_hash::crc32(bytes), length, length].iter().flat_map(|field| field.to_le_bytes()));
        common.extend([name_length, 0].iter().flat_map(|field| field.to_le_bytes()));
        out.extend([b"PK\x03\x04", &common[..], name.as_bytes(), bytes].concat());
        directory.extend([b"PK\x01\x02", &NEEDED.to_le_bytes()[..], &common].concat());
        // No comment, on the first disk, with no attributes.
        directory.extend([0; 10]);
        directory.extend([&at.to_le_bytes()[..], name.as_bytes()].concat());
    }
    let count = ctx(u16::try_from(files.len()), "the package has too many files")?.to_le_bytes();
    let (start, length) = (size(out.len())?.to_le_bytes(), size(directory.len())?.to_le_bytes());
    out.extend(directory);
    out.extend([b"PK\x05\x06\0\0\0\0", &count[..], &count, &length, &start, &[0; 2]].concat());
    Ok(out)
}
