//! `rt upgrade`: another version of rt in place of this one.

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

/// What was asked for.
enum Asked {
    /// The version of before.
    Back,
    /// The files of the version in use.
    Again,
    /// A release.
    Release(Which),
}

/// Installs a release and uses it, or goes back to the version of before.
pub fn run(invocation: &Invocation) -> Output {
    let asked = match asked(invocation) {
        Ok(asked) => asked,
        Err(message) => return Output::usage(&UsageError { message, command: Some(invocation.command.name) }),
    };
    match upgraded(invocation, &asked) {
        Ok(_) if invocation.has("--quiet") => Output::default(),
        Ok(Done::Same(version)) => Output::text(format!("rt {version} is the version in use\n")),
        Ok(Done::Again(version)) => Output::text(format!("rt {version} is installed again\n")),
        Ok(Done::Changed { from, to }) => {
            Output::text(format!("rt {to} is in use; `rt upgrade --rollback` goes back to {from}\n"))
        }
        Err(Failure::Refused(why)) => Output::error(&why, exit::FAILURE),
        Err(Failure::Machine(why)) => Output::error(&why, exit::ENVIRONMENT),
    }
}

fn asked(invocation: &Invocation) -> Result<Asked, String> {
    let (version, channel) = (invocation.value("--version"), invocation.value("--channel"));
    let has_release = version.is_some() || channel.is_some();
    let is_again = invocation.has("--reinstall");
    if invocation.has("--rollback") {
        let is_alone = !has_release && !is_again;
        return if is_alone { Ok(Asked::Back) } else { Err("`--rollback` goes without other options".to_owned()) };
    }
    if is_again {
        return if has_release { Err("`--reinstall` goes without other options".to_owned()) } else { Ok(Asked::Again) };
    }
    let which = match (version, channel) {
        (Some(_), Some(_)) => Err("`--version` and `--channel` do not go together".to_owned()),
        (Some(version), None) if Version::parse(version).is_some() => Ok(Which::Version(version.to_owned())),
        (Some(version), None) => Err(format!("`{version}` is not a version: it is written like `1.2.3`")),
        (None, Some("nightly")) => Ok(Which::Nightly),
        (None, _) => Ok(Which::Stable),
    };
    which.map(Asked::Release)
}

fn upgraded(invocation: &Invocation, asked: &Asked) -> Result<Done, Failure> {
    let home = Home::of(&toolchain())?;
    if matches!(asked, Asked::Back) {
        return home.roll_back();
    }
    let is_here = matches!(asked, Asked::Release(Which::Version(version)) if home.has(version));
    if invocation.offline() && !is_here {
        return Err(Failure::Machine("a release is downloaded, and the command runs without a network".to_owned()));
    }
    let place = std::env::var(env_var(PLACE)).unwrap_or_else(|_| RELEASES.to_owned());
    let keys = keys().map_err(Failure::Refused)?;
    let source = Source { address: place.trim_end_matches('/'), keys: &keys };
    let mut client = Client::new().map_err(Failure::Machine)?;
    match asked {
        Asked::Release(which) => home.upgrade(&mut client, &source, which, HOST.name),
        _ => home.reinstall(&mut client, &source, HOST.name),
    }
}
