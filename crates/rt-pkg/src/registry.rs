//! The client of a registry (061 `contracts/api-registry.md`): the versions of a package, its archives and the
//! advisories. What it reads stays in the cache of the user, for `--offline`.

use std::fs;
use std::path::PathBuf;

use rt_http_proto::http1::Request;
use rt_json_core::{Value, parse};
use rtc_diag::Code;

use crate::archive::{CHECKSUM, MAX_ARCHIVE, checksum};
use crate::http::{Address, Client};
use crate::name::parts;
use crate::range::Requirement;
use crate::trouble::Trouble;
use crate::version::Version;

/// The most bytes of what a registry says of a package, or of its advisories.
const MAX_TEXT: usize = 64 << 20;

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

/// The registries of a project, and what they have said.
#[derive(Debug)]
pub struct Registries {
    client: Option<Client>,
    cache: PathBuf,
    is_offline: bool,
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

fn unreachable(registry: &str, why: &str) -> Trouble {
    Trouble::of(Code::DepSource, format!("cannot read the registry `{registry}`: {why}"))
}

impl Registries {
    /// The registries, read through the cache in a folder; with `is_offline`, only what is there.
    #[must_use]
    pub const fn new(cache: PathBuf, is_offline: bool) -> Self {
        Self { client: None, cache, is_offline }
    }

    /// Whether they are read without the network.
    #[must_use]
    pub const fn is_offline(&self) -> bool {
        self.is_offline
    }

    /// The body of an answer; nothing when the registry does not have it.
    fn get(&mut self, registry: &str, path: &str, max: usize) -> Result<Option<Vec<u8>>, Trouble> {
        let base = registry.trim_end_matches('/');
        if Address::parse(base).is_none() {
            return Err(unreachable(registry, "it is not an address that starts with https:// or http://"));
        }
        let client = match &mut self.client {
            Some(client) => client,
            None => self.client.insert(Client::new().map_err(|why| unreachable(registry, &why))?),
        };
        let answer = client.send(&format!("{base}/api/v1/{path}"), &Request::new("GET", "/"), max);
        let answer = answer.map_err(|why| unreachable(registry, &why))?;
        match answer.status {
            200 => Ok(Some(answer.body)),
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
        let place = self.place(registry, name);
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
        let Some(bytes) = self.kept(registry, &format!("packages/{scope}/{word}"), name)? else { return Ok(None) };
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
        let found = self.get(registry, &format!("packages/{scope}/{word}/{version}/archive"), MAX_ARCHIVE)?;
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

    /// The advisories of a registry.
    ///
    /// # Errors
    ///
    /// When the registry does not answer, or not as its contract says.
    pub fn advisories(&mut self, registry: &str) -> Result<Vec<Advisory>, Trouble> {
        let bytes =
            self.kept(registry, "advisories", "advisories")?.unwrap_or_else(|| br#"{"advisories":[]}"#.to_vec());
        advisories(&bytes).ok_or_else(|| unreachable(registry, "its advisories are not what a registry says"))
    }
}
