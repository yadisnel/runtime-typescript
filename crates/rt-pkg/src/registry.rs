//! The client of a registry (061 `contracts/api-registry.md`): the versions of a package, its archives and the
//! advisories. What it reads stays in the cache of the user, for `--offline`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use rt_http_proto::http1::{Request, Response};
use rt_json_core::{Value, parse};
use rtc_diag::Code;

use crate::account::escaped;
use crate::archive::{CHECKSUM, Files, MAX_ARCHIVE, MAX_COMPILED, checksum, unpack_compiled};
use crate::http::{Address, Client};
use crate::lock::Package;
use crate::name::parts;
use crate::range::Requirement;
use crate::trouble::Trouble;
use crate::verify::{self, Compiled, Key, Provenance, Seal};
use crate::version::Version;

/// The most bytes of what a registry says of a package, or of its advisories.
const MAX_TEXT: usize = 64 << 20;
/// The path of the packages of a registry.
const PACKAGES: &str = "/api/v1/packages/";
/// The path of its advisories.
const ADVISORIES: &str = "/api/v1/advisories";
/// The path of its search, before the words.
const SEARCH: &str = "/api/v1/search?q=";
/// The path of the keys that sign the versions.
const KEYS: &str = "/.well-known/rt-registry-keys";

/// The field with the signature of the compiled code of a version.
pub const SIGNATURE: &str = "rt-signature";

/// A version of a package in a registry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// The version.
    pub version: Version,
    /// The checksum of its archive.
    pub checksum: String,
    /// The versions of rt it works with.
    pub rt: Requirement,
    /// What it needs.
    pub needs: Vec<(String, Requirement)>,
    /// Whether its author withdrew it.
    pub is_yanked: bool,
    /// Its signature; none when the registry gives none.
    pub seal: Option<Seal>,
}

/// How serious an advisory is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Of little importance.
    Low,
    /// Between the two.
    Medium,
    /// To correct soon.
    High,
    /// To correct now.
    Critical,
}

impl Severity {
    /// Every severity, from the least serious.
    pub const ALL: [Self; 4] = [Self::Low, Self::Medium, Self::High, Self::Critical];

    /// Its name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Critical => "critical",
        }
    }

    /// The severity of a name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|severity| severity.name() == name)
    }
}

/// A known problem of some versions of a package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Advisory {
    /// Its number.
    pub id: String,
    /// The package.
    pub package: String,
    /// The versions with the problem.
    pub affected: Requirement,
    /// The first version without it.
    pub fixed: Option<Version>,
    /// How serious it is.
    pub severity: Severity,
    /// What it is.
    pub description: String,
}

/// A package that a search gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// Its name.
    pub name: String,
    /// Its last version.
    pub version: String,
    /// What its author says of it.
    pub description: String,
}

/// The registries of a project, and what they have said.
#[derive(Debug)]
pub struct Registries {
    client: Option<Client>,
    cache: PathBuf,
    is_offline: bool,
    /// The keys that each registry has said.
    keys: BTreeMap<String, Vec<Key>>,
    /// What has a right signature: the registry, the name and version of the package, its checksum, the key and the
    /// provenance.
    checked: BTreeSet<[String; 6]>,
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key)?.as_str().map(str::to_owned)
}

fn release(value: &Value) -> Option<Release> {
    let need = |(name, value): (&str, &Value)| Some((name.to_owned(), Requirement::parse(value.as_str()?)?));
    let needs = match value.get("dependencies") {
        Some(needs) => needs.as_object()?.iter().map(need).collect::<Option<_>>()?,
        None => Vec::new(),
    };
    Some(Release {
        version: Version::parse(&text(value, "version")?)?,
        checksum: text(value, "checksum").filter(|sum| sum.starts_with(CHECKSUM))?,
        rt: value.get("rt").map_or(Some(Requirement::any()), |rt| Requirement::parse(rt.as_str()?))?,
        needs,
        is_yanked: value.get("yanked").and_then(Value::as_bool).unwrap_or(false),
        seal: match value.get("signature") {
            Some(_) => Some(verify::seal(value)?),
            None => None,
        },
    })
}

fn releases(bytes: &[u8], name: &str) -> Option<Vec<Release>> {
    let value = parse(bytes).ok().filter(|value| text(value, "name").as_deref() == Some(name))?;
    value.get("versions")?.as_array()?.iter().map(release).collect()
}

fn advisory(value: &Value) -> Option<Advisory> {
    Some(Advisory {
        id: text(value, "id")?,
        package: text(value, "package")?,
        affected: Requirement::parse(&text(value, "affected")?)?,
        fixed: match value.get("fixed") {
            None | Some(Value::Null) => None,
            Some(fixed) => Some(Version::parse(fixed.as_str()?)?),
        },
        severity: Severity::from_name(&text(value, "severity")?)?,
        description: text(value, "description")?,
    })
}

fn advisories(bytes: &[u8]) -> Option<Vec<Advisory>> {
    parse(bytes).ok()?.get("advisories")?.as_array()?.iter().map(advisory).collect()
}

fn found(bytes: &[u8]) -> Option<Vec<Found>> {
    let one = |value: &Value| {
        let version = text(value, "version").filter(|version| Version::parse(version).is_some())?;
        Some(Found { name: text(value, "name")?, version, description: text(value, "description")? })
    };
    parse(bytes).ok()?.get("packages")?.as_array()?.iter().map(one).collect()
}

fn unreachable(registry: &str, why: &str) -> Trouble {
    Trouble::of(Code::DepSource, format!("cannot read the registry `{registry}`: {why}"))
}

impl Registries {
    /// The registries, read through the cache in a folder; with `is_offline`, only what is there.
    #[must_use]
    pub const fn new(cache: PathBuf, is_offline: bool) -> Self {
        Self { client: None, cache, is_offline, keys: BTreeMap::new(), checked: BTreeSet::new() }
    }

    /// Whether they are read without the network.
    #[must_use]
    pub const fn is_offline(&self) -> bool {
        self.is_offline
    }

    /// The body of an answer; nothing when the registry does not have it.
    fn get(&mut self, registry: &str, path: &str, max: usize) -> Result<Option<Vec<u8>>, Trouble> {
        Ok(self.answer(registry, path, max)?.map(|answer| answer.body))
    }

    /// An answer; nothing when the registry does not have what is asked for.
    fn answer(&mut self, registry: &str, path: &str, max: usize) -> Result<Option<Response>, Trouble> {
        let base = registry.trim_end_matches('/');
        if Address::parse(base).is_none() {
            return Err(unreachable(registry, "it is not an address that starts with https:// or http://"));
        }
        let client = match &mut self.client {
            Some(client) => client,
            None => self.client.insert(Client::new().map_err(|why| unreachable(registry, &why))?),
        };
        let answer = client.send(&format!("{base}{path}"), &Request::new("GET", "/"), max);
        let answer = answer.map_err(|why| unreachable(registry, &why))?;
        match answer.status {
            200 => Ok(Some(answer)),
            404 => Ok(None),
            status => Err(unreachable(registry, &format!("it answers with the status {status}"))),
        }
    }

    /// Where an answer stays in the cache.
    fn place(&self, registry: &str, name: &str) -> PathBuf {
        let sum = checksum(registry.trim_end_matches('/').as_bytes());
        self.cache.join("registry").join(&sum[CHECKSUM.len()..]).join(format!("{name}.json"))
    }

    /// An answer in JSON: from the registry, which then stays in the cache, or from the cache.
    fn kept(&mut self, registry: &str, path: &str, name: &str) -> Result<Option<Vec<u8>>, Trouble> {
        // What is of no package has a name that no package can have.
        let place = if path.starts_with(PACKAGES) { name.to_owned() } else { format!(".{name}") };
        let place = self.place(registry, &place);
        if self.is_offline {
            return fs::read(&place).map(Some).map_err(|_| {
                Trouble::of(
                    Code::DepSource,
                    format!("`{name}` of `{registry}` is not in the cache, and `--offline` was given"),
                )
            });
        }
        let found = self.get(registry, path, MAX_TEXT)?;
        if let Some(bytes) = &found {
            // Without the cache the next run asks again.
            let _ = place.parent().map(fs::create_dir_all).transpose().and_then(|_| fs::write(&place, bytes));
        }
        Ok(found)
    }

    /// The versions of a package; nothing when the registry does not have it.
    ///
    /// # Errors
    ///
    /// When the registry does not answer, or not as its contract says.
    pub fn releases(&mut self, registry: &str, name: &str) -> Result<Option<Vec<Release>>, Trouble> {
        let (scope, word) = parts(name);
        let Some(bytes) = self.kept(registry, &format!("{PACKAGES}{scope}/{word}"), name)? else { return Ok(None) };
        let wrong = || unreachable(registry, &format!("what it says of `{name}` is not what a registry says"));
        releases(&bytes, name).map(Some).ok_or_else(wrong)
    }

    /// The archive of a version, with the checksum that is expected.
    ///
    /// # Errors
    ///
    /// When the registry does not answer, or gives something else.
    pub fn archive(&mut self, registry: &str, name: &str, version: &str, sum: &str) -> Result<Vec<u8>, Trouble> {
        if self.is_offline {
            let message = format!("`{name}` {version} is not in the cache, and `--offline` was given");
            return Err(Trouble::of(Code::DepSource, message));
        }
        let (scope, word) = parts(name);
        let found = self.get(registry, &format!("{PACKAGES}{scope}/{word}/{version}/archive"), MAX_ARCHIVE)?;
        let missing =
            || Trouble::of(Code::DepNotFound, format!("`{registry}` does not have `{name}` {version} any more"));
        let bytes = found.ok_or_else(missing)?;
        let given = checksum(&bytes);
        if given == sum {
            return Ok(bytes);
        }
        let message = format!("the archive of `{name}` {version} from `{registry}` is not the one expected");
        Err(Code::DepChecksum
            .diagnostic(message)
            .note(format!("expected {sum}"))
            .note(format!("received {given}"))
            .into())
    }

    /// The files of the cache with the compiled code of a version, which the registry built and signed; nothing without
    /// the network, or when the registry has none.
    ///
    /// # Errors
    ///
    /// When the registry does not answer, or gives what it did not sign.
    pub fn compiled(&mut self, registry: &str, code: &Compiled<'_>) -> Result<Option<Files>, Trouble> {
        if self.is_offline {
            return Ok(None);
        }
        let Compiled { name, version, target, toolchain, .. } = code;
        let (scope, word) = parts(name);
        let path = format!("{PACKAGES}{scope}/{word}/{version}/ir/{target}?toolchain={toolchain}");
        let Some(answer) = self.answer(registry, &path, MAX_COMPILED)? else { return Ok(None) };
        let refused = |why: String| {
            let message = format!("`{registry}` did not sign the compiled code of `{name}` {version}");
            Trouble::from(Code::DepSignature.diagnostic(message).note(why))
        };
        let field = answer.header(SIGNATURE).ok_or_else(|| refused("it has no signature".to_owned()))?;
        code.verify(self.signers(registry)?, &checksum(&answer.body), field).map_err(refused)?;
        let wrong = |why: String| {
            Trouble::of(Code::DepArchive, format!("the compiled code of the package `{name}` {version} {why}"))
        };
        unpack_compiled(&answer.body).map(Some).map_err(wrong)
    }

    /// The keys that a registry signs with.
    fn signers(&mut self, registry: &str) -> Result<&[Key], Trouble> {
        if !self.keys.contains_key(registry) {
            let wrong = || unreachable(registry, "its keys are not what a registry says");
            let bytes = self.kept(registry, KEYS, "keys")?.ok_or_else(wrong)?;
            self.keys.insert(registry.to_owned(), verify::keys(&bytes).ok_or_else(wrong)?);
        }
        Ok(&self.keys[registry])
    }

    /// Checks that a registry signed a version.
    ///
    /// # Errors
    ///
    /// `dep::signature` when it did not, or when it does not say its keys.
    pub fn verify(&mut self, registry: &str, name: &str, release: &Release) -> Result<(), Trouble> {
        let refused = |why: String| {
            let message = format!("`{registry}` did not sign `{name}` {}", release.version);
            Trouble::from(Code::DepSignature.diagnostic(message).note(why))
        };
        let Some(seal) = &release.seal else { return Err(refused("the version has no signature".to_owned())) };
        let version = release.version.to_string();
        let known = [registry, name, &version, &release.checksum, &seal.signer, seal.provenance.name()];
        let known = known.map(str::to_owned);
        if !self.checked.contains(&known) {
            verify::verify(self.signers(registry)?, name, &version, &release.checksum, seal).map_err(refused)?;
            self.checked.insert(known);
        }
        Ok(())
    }

    /// Checks that a registry signed a locked package with the key and the provenance of the lock.
    ///
    /// # Errors
    ///
    /// `dep::signature` when it did not.
    pub fn check(&mut self, registry: &str, package: &Package) -> Result<(), Trouble> {
        let Package { name, version, checksum, signer, is_proven, .. } = package;
        let (sum, key) = (checksum.as_deref().unwrap_or_default(), signer.as_deref().unwrap_or_default());
        let provenance = if *is_proven { Provenance::Verified } else { Provenance::Unverified };
        let known = [registry, name, version, sum, key, provenance.name()].map(str::to_owned);
        if self.checked.contains(&known) {
            return Ok(());
        }
        let releases = self.releases(registry, name)?.unwrap_or_default();
        let release = releases.iter().find(|one| one.version.to_string() == *version);
        let is_sealed = |seal: &Seal| seal.signer == key && seal.provenance == provenance;
        let is_locked = |release: &&Release| release.checksum == sum && release.seal.as_ref().is_some_and(is_sealed);
        let refused = || {
            let message = format!("`{registry}` did not sign `{name}` {version} as `rt.lock` says");
            Trouble::from(Code::DepSignature.diagnostic(message))
        };
        self.verify(registry, name, release.filter(is_locked).ok_or_else(refused)?)
    }

    /// The packages of a registry that fit some words best; the last ones that were published, without words.
    ///
    /// # Errors
    ///
    /// When the registry does not answer, or not as its contract says, and always without the network.
    pub fn search(&mut self, registry: &str, words: &str) -> Result<Vec<Found>, Trouble> {
        if self.is_offline {
            let message = format!("a search in `{registry}` needs the network, and `--offline` was given");
            return Err(Trouble::of(Code::DepSource, message));
        }
        let bytes = self.get(registry, &format!("{SEARCH}{}", escaped(words)), MAX_TEXT)?;
        let wrong = || unreachable(registry, "what it finds is not what a registry says");
        bytes.and_then(|bytes| found(&bytes)).ok_or_else(wrong)
    }

    /// The advisories of a registry.
    ///
    /// # Errors
    ///
    /// When the registry does not answer, or not as its contract says.
    pub fn advisories(&mut self, registry: &str) -> Result<Vec<Advisory>, Trouble> {
        let bytes = self.kept(registry, ADVISORIES, "advisories")?.unwrap_or_else(|| br#"{"advisories":[]}"#.to_vec());
        advisories(&bytes).ok_or_else(|| unreachable(registry, "its advisories are not what a registry says"))
    }
}
