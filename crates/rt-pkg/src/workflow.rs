//! Publishing from a workflow of GitHub (061 FR-012): the workflow has no token of the registry. GitHub says who it is
//! with a signed text, and the registry changes that text for a token of one package that lasts some minutes.

use rt_http_proto::http1::Request;
use rt_json_core::{Value, parse};

use crate::account::{Account, Failure, MAX_ANSWER, escaped, form, is_private, plain, text, unreachable};
use crate::http::{Address, Client};

/// Where GitHub gives the identity of a workflow that has the permission `id-token: write`, and what to show there.
pub const ADDRESS_VARIABLE: &str = "ACTIONS_ID_TOKEN_REQUEST_URL";
/// The variable with what to show there.
pub const SECRET_VARIABLE: &str = "ACTIONS_ID_TOKEN_REQUEST_TOKEN";
/// The names of RFC 8693 for an exchange of a JWT.
const EXCHANGE: &str = "urn:ietf:params:oauth:grant-type:token-exchange";
const JWT: &str = "urn:ietf:params:oauth:token-type:jwt";

/// A workflow that is running.
#[derive(Clone, PartialEq, Eq)]
pub struct Workflow {
    /// Where its identity is asked for.
    pub address: String,
    /// What to show there.
    pub secret: String,
}

impl std::fmt::Debug for Workflow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Workflow").field("address", &self.address).finish_non_exhaustive()
    }
}

impl Workflow {
    /// The one that these variables tell of, if there is one.
    pub fn of(variable: impl Fn(&str) -> Option<String>) -> Option<Self> {
        let given = |name| variable(name).filter(|value| !value.is_empty());
        Some(Self { address: given(ADDRESS_VARIABLE)?, secret: given(SECRET_VARIABLE)? })
    }

    /// Its identity for a registry, which only that registry takes.
    fn identity(&self, registry: &str) -> Result<String, Failure> {
        let wrong = |why: &str| Failure::Refused(format!("GitHub does not say which workflow this is: {why}"));
        let join = if self.address.contains('?') { '&' } else { '?' };
        let address = format!("{}{join}audience={}", self.address, escaped(registry));
        if !Address::parse(&address).is_some_and(|address| is_private(&address)) {
            return Err(wrong("its address does not start with https://"));
        }
        let request = Request::new("GET", "/")
            .header("Accept", "application/json")
            .header("Authorization", &format!("Bearer {}", self.secret));
        let answer = Client::new().and_then(|mut client| client.send(&address, &request, MAX_ANSWER));
        let answer = answer.map_err(|why| wrong(&why))?;
        if answer.status != 200 {
            return Err(wrong(&format!("it answers with the status {}", answer.status)));
        }
        let value = parse(&answer.body).ok().and_then(|value| text(&value, "value"));
        value.ok_or_else(|| wrong("its answer has no identity"))
    }

    /// The account of the workflow in a registry, which publishes one package.
    ///
    /// # Errors
    ///
    /// When GitHub gives no identity, or the registry does not take it.
    pub fn account(&self, registry: &str, package: &str) -> Result<Account, Failure> {
        let registry = registry.trim_end_matches('/');
        let mut nobody = Account::new(registry, None)?;
        let identity = self.identity(registry)?;
        let body = form(&[
            ("grant_type", EXCHANGE),
            ("subject_token", &identity),
            ("subject_token_type", JWT),
            ("resource", package),
        ]);
        let answer = nobody.ask_form("oidc/token", body)?;
        let value = parse(&answer.body).unwrap_or(Value::Null);
        if (200..300).contains(&answer.status)
            && let Some(token) = text(&value, "access_token").filter(|token| !token.is_empty())
        {
            return Account::new(registry, Some(token));
        }
        match text(&value, "error_description") {
            Some(why) if (400..500).contains(&answer.status) => Err(Failure::Refused(plain(&why))),
            _ => {
                Err(Failure::Registry(unreachable(registry, &format!("it answers with the status {}", answer.status))))
            }
        }
    }
}
