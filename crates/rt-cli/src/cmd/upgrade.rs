//! `rt upgrade`: another version of rt in place of this one (058 FR-007).

use rt_names::{LINUX_ARM64, LINUX_X64, RELEASES, Target, env_var};
use rt_pkg::http::Client;
use rt_pkg::installed::{Done, Failure, Home, Source, Which};
use rt_pkg::release::keys;
use rt_pkg::version::Version;
use rt_project::project::toolchain;

use crate::args::{Invocation, UsageError};
use crate::commands::{Output, exit};

/// What this machine runs.
const HOST: Target = if cfg!(target_arch = "x86_64") { LINUX_X64 } else { LINUX_ARM64 };

/// The variable with the address of a copy of the releases. The keys are the same for it.
const PLACE: &str = "RELEASES";

/// Installs a release and uses it, or goes back to the version of before.
pub fn run(invocation: &Invocation) -> Output {
    let which = match which(invocation) {
        Ok(which) => which,
        Err(message) => return Output::usage(&UsageError { message, command: Some(invocation.command.name) }),
    };
    match upgraded(invocation, which.as_ref()) {
        Ok(_) if invocation.has("--quiet") => Output::default(),
        Ok(Done::Same(version)) => Output::text(format!("rt {version} is the version in use\n")),
        Ok(Done::Changed { from, to }) => {
            Output::text(format!("rt {to} is in use; `rt upgrade --rollback` goes back to {from}\n"))
        }
        Err(Failure::Refused(why)) => Output::error(&why, exit::FAILURE),
        Err(Failure::Machine(why)) => Output::error(&why, exit::ENVIRONMENT),
    }
}

/// The release that was asked for; nothing to go back.
fn which(invocation: &Invocation) -> Result<Option<Which>, String> {
    let (version, channel) = (invocation.value("--version"), invocation.value("--channel"));
    if invocation.has("--rollback") {
        let is_alone = version.is_none() && channel.is_none();
        return if is_alone { Ok(None) } else { Err("`--rollback` goes without other options".to_owned()) };
    }
    match (version, channel) {
        (Some(_), Some(_)) => Err("`--version` and `--channel` do not go together".to_owned()),
        (Some(version), None) if Version::parse(version).is_some() => Ok(Some(Which::Version(version.to_owned()))),
        (Some(version), None) => Err(format!("`{version}` is not a version: it is written like `1.2.3`")),
        (None, None | Some("stable")) => Ok(Some(Which::Stable)),
        (None, Some("nightly")) => Ok(Some(Which::Nightly)),
        (None, Some(other)) => Err(format!("there is no channel `{other}`: use `stable` or `nightly`")),
    }
}

fn upgraded(invocation: &Invocation, which: Option<&Which>) -> Result<Done, Failure> {
    let home = Home::of(&toolchain())?;
    let Some(which) = which else { return home.roll_back() };
    if invocation.offline() {
        return Err(Failure::Machine("a release is downloaded, and the command runs without a network".to_owned()));
    }
    let place = std::env::var(env_var(PLACE)).unwrap_or_else(|_| RELEASES.to_owned());
    let keys = keys().map_err(Failure::Refused)?;
    let source = Source { address: place.trim_end_matches('/'), keys: &keys };
    let mut client = Client::new().map_err(Failure::Machine)?;
    home.upgrade(&mut client, &source, which, HOST.name)
}
