//! `cargo xtask release`: signs the archives of a version with their bill of materials and the statement of how they were
//! built, and publishes them as a release of GitHub once the owner says so (058 FR-005, FR-006 and FR-009).

use std::path::{Path, PathBuf};
use std::process::Command;

use rt_crypto::curve25519::Ed25519KeyPair;
use rt_hash::sha256;
use rt_json_core::{Object, Value, to_string};
use rt_names::{PRODUCT, RELEASES, TARGETS};
use rt_pkg::archive::hex;
use rt_pkg::release::{Key, MANIFEST, Manifest, SIGNATURE};

use crate::ctx;
use crate::sign::Vault;

/// The type of what the statement has inside its envelope.
const STATEMENT: &str = "application/vnd.in-toto+json";
/// The mark of `scripts/install.sh` where the keys go.
const KEYS_MARK: &str = "@KEYS@";
/// The start of an Ed25519 public key in the DER of RFC 8410, before its 32 bytes.
const DER: [u8; 12] = [0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00];
/// The release whose manifest is that of the last version of the channel.
const CHANNEL: &str = "nightly";
/// The crate that links LLVM (052).
const LLVM_CRATE: &str = "crates/rtc-codegen-llvm";

/// What a release is made from.
#[derive(Clone, Debug)]
pub struct Plan<'a> {
    /// The root of the repository.
    pub root: &'a Path,
    /// The folder with the reports of the external audit.
    pub audits: &'a Path,
    /// The folder with the archive and the manifest of each host, in `<folder>/<host>/`.
    pub folder: &'a Path,
    /// The version.
    pub version: &'a str,
    /// The commit that was built.
    pub commit: &'a str,
    /// The keys that this version trusts.
    pub keys: &'a [Key],
}

/// Who asks the person that runs the command, and with what it publishes.
pub struct Publisher<'a> {
    /// The program `gh`.
    pub program: String,
    /// Asks a question and gives what the person writes.
    pub ask: &'a mut dyn FnMut(&str) -> Result<String, String>,
}

impl std::fmt::Debug for Publisher<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Publisher").field("program", &self.program).finish_non_exhaustive()
    }
}

fn text(value: impl Into<String>) -> Value {
    Value::String(value.into())
}

fn object<const N: usize>(fields: [(&str, Value); N]) -> Value {
    Value::Object(fields.into_iter().collect())
}

fn json(value: &Value) -> Result<String, String> {
    to_string(value).map_err(|error| format!("cannot write JSON: {error:?}"))
}

/// Base64 with its padding (RFC 4648).
#[must_use]
pub fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let part = |at: usize| u32::from(chunk.get(at).copied().unwrap_or(0));
        let all = part(0) << 16 | part(1) << 8 | part(2);
        for at in 0..4 {
            let digit = DIGITS[(all >> (18 - 6 * at) & 63) as usize];
            out.push(if at <= chunk.len() { char::from(digit) } else { '=' });
        }
    }
    out
}

/// The installer with the keys in it: a line for each one, `<name> <first day> <last day> <key as openssl reads it>`.
///
/// # Errors
///
/// When the script has no place for them.
pub fn installer(script: &str, keys: &[Key]) -> Result<String, String> {
    let line = |key: &Key| {
        let der = [&DER[..], &key.public].concat();
        format!("{} {} {} {}", key.name, key.from, key.until, base64(&der))
    };
    if script.matches(KEYS_MARK).count() != 1 {
        return Err(format!("scripts/install.sh has not one `{KEYS_MARK}`"));
    }
    Ok(script.replace(KEYS_MARK, &keys.iter().map(line).collect::<Vec<_>>().join("\n")))
}

/// A crate of the workspace: its name, its license, and the code it was copied from with its commit.
struct Part {
    name: String,
    license: String,
    original: Option<(String, String)>,
}

fn read(path: &Path) -> Result<String, String> {
    ctx(std::fs::read_to_string(path), path.display())
}

fn parts(root: &Path) -> Result<Vec<Part>, String> {
    let origin = read(&root.join("third-party/files.md"))?;
    let shared = crate::manifest::entries(&read(&root.join("Cargo.toml"))?);
    let shared = crate::manifest::get(&shared, "workspace.package", "license").unwrap_or_default().to_owned();
    let crates = root.join("crates");
    let mut names = Vec::new();
    for entry in ctx(std::fs::read_dir(&crates), crates.display())? {
        let path = ctx(entry, crates.display())?.path();
        if path.join("Cargo.toml").is_file() {
            names.extend(path.file_name().map(|name| name.to_string_lossy().into_owned()));
        }
    }
    names.sort_unstable();
    let part = |name: String| {
        let entries = crate::manifest::entries(&read(&crates.join(&name).join("Cargo.toml"))?);
        let license = crate::manifest::get(&entries, "package", "license").unwrap_or(&shared).to_owned();
        let start = format!("### `crates/{name}` from `");
        let original = origin.lines().find_map(|line| line.strip_prefix(start.as_str())?.strip_suffix('`'));
        let original = original.and_then(|rest| rest.split_once("` at `"));
        Ok(Part { license, original: original.map(|(from, at)| (from.to_owned(), at.to_owned())), name })
    };
    names.into_iter().map(part).collect()
}

fn component(name: &str, version: &str, license: &str) -> Object {
    let reference = format!("{name}@{version}");
    let fields = [("type", "library"), ("bom-ref", &reference), ("name", name), ("version", version)];
    let mut out: Object = fields.into_iter().map(|(key, value)| (key, text(value))).collect();
    out.insert("licenses", Value::Array(vec![object([("expression", text(license))])]));
    out
}

/// The bill of materials of the toolchain in `CycloneDX` 1.6 JSON: each crate of the workspace, with the code it was
/// copied from, and LLVM once a crate links it.
///
/// # Errors
///
/// When a file of the repository cannot be read, or LLVM is not pinned.
pub fn bill(root: &Path, version: &str) -> Result<String, String> {
    let mut components = Vec::new();
    for part in parts(root)? {
        let mut out = component(&part.name, version, &part.license);
        if let Some((from, at)) = &part.original {
            let original = object([("type", text("library")), ("name", text(from)), ("version", text(at))]);
            out.insert("pedigree", object([("ancestors", Value::Array(vec![original]))]));
        }
        components.push(Value::Object(out));
    }
    if root.join(LLVM_CRATE).is_dir() {
        let pinned = read(&root.join("scripts/fetch-pinned.sh"))?;
        let rows = pinned.lines().map(|line| line.trim().trim_matches('"').split('|').collect::<Vec<_>>());
        let row = rows.into_iter().find(|row| row.len() == 5 && row[0] == "llvm-project");
        let row = row.ok_or("scripts/fetch-pinned.sh has no `llvm-project`")?;
        let mut llvm = component("llvm", row[1], "Apache-2.0 WITH LLVM-exception");
        let sum = object([("alg", text("SHA-256")), ("content", text(row[3]))]);
        llvm.insert("hashes", Value::Array(vec![sum]));
        let source = object([("type", text("source-distribution")), ("url", text(row[4]))]);
        llvm.insert("externalReferences", Value::Array(vec![source]));
        components.push(Value::Object(llvm));
    }
    let own = [("type", "application"), ("bom-ref", PRODUCT), ("name", PRODUCT), ("version", version)];
    let own = Value::Object(own.into_iter().map(|(key, value)| (key, text(value))).collect());
    json(&object([
        ("bomFormat", text("CycloneDX")),
        ("specVersion", text("1.6")),
        ("version", Value::from(1_i64)),
        ("metadata", object([("component", own)])),
        ("components", Value::Array(components)),
    ]))
}

/// What the signature of an envelope covers: the "pre-authentication encoding" of DSSE.
fn covered(kind: &str, body: &str) -> Vec<u8> {
    format!("DSSEv1 {} {kind} {} {body}", kind.len(), body.len()).into_bytes()
}

/// The statement of how the files were built (SLSA provenance 1), in an envelope with its signature.
///
/// # Errors
///
/// When it cannot be written as JSON.
pub fn provenance(
    plan: &Plan<'_>,
    files: &[(String, String)],
    (key, pair): (&Key, &Ed25519KeyPair),
) -> Result<String, String> {
    let repository = RELEASES.trim_end_matches("/releases");
    let subject =
        |(name, sum): &(String, String)| object([("name", text(name)), ("digest", object([("sha256", text(sum))]))]);
    let source = object([
        ("uri", text(format!("git+{repository}@refs/tags/v{}", plan.version))),
        ("digest", object([("gitCommit", text(plan.commit))])),
    ]);
    let contract = "contracts/api-distribution.md";
    let definition = object([
        ("buildType", text(format!("{repository}/blob/{}/{contract}", plan.commit))),
        ("externalParameters", object([("version", text(plan.version))])),
        ("resolvedDependencies", Value::Array(vec![source])),
    ]);
    let builder = format!("{repository}/blob/{}/docker/dev.Dockerfile", plan.commit);
    let predicate = object([
        ("buildDefinition", definition),
        ("runDetails", object([("builder", object([("id", text(builder))]))])),
    ]);
    let body = json(&object([
        ("_type", text("https://in-toto.io/Statement/v1")),
        ("subject", Value::Array(files.iter().map(subject).collect())),
        ("predicateType", text("https://slsa.dev/provenance/v1")),
        ("predicate", predicate),
    ]))?;
    let signature = base64(&pair.sign(&covered(STATEMENT, &body)));
    let signature = object([("keyid", text(&key.name)), ("sig", text(signature))]);
    let envelope = object([
        ("payloadType", text(STATEMENT)),
        ("payload", text(base64(body.as_bytes()))),
        ("signatures", Value::Array(vec![signature])),
    ]);
    Ok(json(&envelope)? + "\n")
}

/// The manifest with the archives of all the hosts, which have to be of this version and still as they were built.
fn joined(plan: &Plan<'_>) -> Result<(Manifest, Vec<PathBuf>), String> {
    let (mut all, mut paths) = (None, Vec::new());
    for target in TARGETS {
        let folder = plan.folder.join(target.name);
        let mut manifest = Manifest::parse(read(&folder.join(MANIFEST))?.as_bytes())?;
        let archive = manifest.archive(target.name).filter(|_| manifest.version == plan.version).cloned();
        let archive = archive.ok_or_else(|| format!("{} has no archive of {}", folder.display(), plan.version))?;
        let path = folder.join(&archive.name);
        archive.unpack(&ctx(std::fs::read(&path), path.display())?)?;
        paths.push(path);
        manifest.archives = vec![archive];
        all = Some(match all {
            None => manifest,
            Some(Manifest { version, date, key, mut archives }) if date == manifest.date => {
                archives.extend(manifest.archives);
                Manifest { version, date, key, archives }
            }
            Some(other) => return Err(format!("the archives are of {} and {}", other.date, manifest.date)),
        });
    }
    all.map(|manifest| (manifest, paths)).ok_or_else(|| "there is no target".to_owned())
}

/// Writes the files of the release next to the archives, and gives the paths of all of them.
///
/// # Errors
///
/// When an archive is not right, no key signs releases of that day, or a file cannot be read or written.
pub fn prepare(plan: &Plan<'_>, vault: &Vault) -> Result<Vec<PathBuf>, String> {
    let (manifest, mut paths) = joined(plan)?;
    let day = manifest.date.clone();
    let in_force = |key: &&Key| key.from <= day && day <= key.until;
    // The last of the list, so that a new key signs as soon as it can.
    let key = plan.keys.iter().rfind(in_force);
    let key = key.ok_or_else(|| format!("no key of crates/rt-pkg/release-keys.txt signs releases of {day}"))?;
    let bill = bill(plan.root, plan.version)?;
    let bill_name = format!("{PRODUCT}-{}.cdx.json", plan.version);
    let mut sums: Vec<(String, String)> =
        manifest.archives.iter().map(|archive| (archive.name.clone(), archive.sum.clone())).collect();
    sums.push((bill_name.clone(), hex(&sha256(bill.as_bytes()))));
    let script = installer(&read(&plan.root.join("scripts/install.sh"))?, plan.keys)?;
    let seed = vault.read()?;
    let (list, signature) = manifest.signed(&seed, key)?;
    let statement = provenance(plan, &sums, (key, &Ed25519KeyPair::from_seed(&seed)))?;
    let files = [
        (MANIFEST.to_owned(), list.into_bytes()),
        (SIGNATURE.to_owned(), signature.to_vec()),
        ("install.sh".to_owned(), script.into_bytes()),
        (bill_name, bill.into_bytes()),
        (format!("{PRODUCT}-{}.intoto.jsonl", plan.version), statement.into_bytes()),
    ];
    for (name, bytes) in files {
        let path = plan.folder.join(name);
        ctx(std::fs::write(&path, bytes), path.display())?;
        paths.push(path);
    }
    Ok(paths)
}

/// Publishes the files as a release of GitHub, after the owner writes its version.
///
/// # Errors
///
/// When the external audit has not ended, the owner does not say so, or `gh` does not publish it.
pub fn publish(plan: &Plan<'_>, files: &[PathBuf], publisher: &mut Publisher<'_>) -> Result<(), String> {
    crate::audit::has_ended(plan.audits)?;
    let (tag, repository) = (format!("v{}", plan.version), RELEASES.trim_end_matches("/releases"));
    let names = files.iter().filter_map(|path| path.file_name()).map(|name| format!("  {}\n", name.to_string_lossy()));
    let question = format!(
        "This publishes {tag} of {repository} for everybody, from the commit {}, with\n{}and its tag starts the \
         workflow `ci`. Write the version to go on: ",
        plan.commit,
        names.collect::<String>()
    );
    if (publisher.ask)(&question)?.trim() != plan.version {
        return Err("nothing was published".to_owned());
    }
    let repository = repository.trim_start_matches("https://github.com/");
    let title = format!("{PRODUCT} {}", plan.version);
    let mut command = Command::new(&publisher.program);
    command.args(["release", "create", &tag, "--repo", repository, "--target", plan.commit, "--title", &title]);
    command.args(["--notes", &format!("{title}, made from the commit {}.", plan.commit)]);
    if plan.version.contains('-') {
        command.arg("--prerelease");
    }
    if !ends_well(publisher, command.args(files))? {
        return Err(format!("`{}` did not publish {tag}", publisher.program));
    }
    if plan.version.contains('-') { offer(files, repository, publisher) } else { Ok(()) }
}

fn ends_well(publisher: &Publisher<'_>, command: &mut Command) -> Result<bool, String> {
    let status = command.status().map_err(|error| format!("`{}` does not start: {error}", publisher.program))?;
    Ok(status.success())
}

/// Puts the manifest of a version in the release `nightly`, which is what the channel reads. The archives stay in the
/// release of their version.
fn offer(files: &[PathBuf], repository: &str, publisher: &Publisher<'_>) -> Result<(), String> {
    let is_read = |path: &&PathBuf| path.file_name().is_some_and(|name| name == MANIFEST || name == SIGNATURE);
    let files: Vec<&PathBuf> = files.iter().filter(is_read).collect();
    let mut upload = Command::new(&publisher.program);
    upload.args(["release", "upload", CHANNEL, "--clobber", "--repo", repository]).args(&files);
    if ends_well(publisher, &mut upload)? {
        return Ok(());
    }
    // The first time there is no such release.
    let mut create = Command::new(&publisher.program);
    create.args(["release", "create", CHANNEL, "--prerelease", "--repo", repository, "--title", CHANNEL]);
    create.args(["--notes", "The manifest of the last version of the channel."]).args(&files);
    if ends_well(publisher, &mut create)? {
        return Ok(());
    }
    Err(format!("`{}` did not change the channel `{CHANNEL}`", publisher.program))
}
