//! The address of a server, such as `postgres://user:password@host:5432/database?sslmode=require`.

use std::time::Duration;

use crate::failure::{Failure, code};
use crate::postgres::session::Tls;

/// The server of an address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// PostgreSQL.
    Postgres,
    /// MySQL or MariaDB.
    MySql,
}

/// What an address says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    /// The server.
    pub kind: Kind,
    /// The name or the number of its host.
    pub host: String,
    /// Its port.
    pub port: u16,
    /// The user.
    pub user: String,
    /// The password.
    pub password: Option<String>,
    /// The database.
    pub database: Option<String>,
    /// The parameters of the session of PostgreSQL.
    pub parameters: Vec<(String, String)>,
    /// Whether it asks for TLS.
    pub tls: Option<Tls>,
    /// How long to wait for the connection.
    pub connect_timeout: Option<Duration>,
}

impl Kind {
    fn of(scheme: &str) -> Option<Self> {
        match scheme.to_ascii_lowercase().as_str() {
            "postgres" | "postgresql" => Some(Self::Postgres),
            "mysql" | "mariadb" => Some(Self::MySql),
            _ => None,
        }
    }

    fn port(self) -> u16 {
        match self {
            Self::Postgres => 5432,
            Self::MySql => 3306,
        }
    }
}

/// The failure of an address, whose text has none of its values: one of them is the password.
fn wrong(what: &str) -> Failure {
    Failure::new(code::DATABASE, format!("the address of the database {what}"))
}

fn no_host() -> Failure {
    wrong("has no host that can be read")
}

/// A piece of the address with its `%` sequences decoded.
fn decoded(text: &str) -> Result<String, Failure> {
    let malformed = || wrong("has a % without its two digits");
    let mut pieces = text.split('%');
    let mut bytes = pieces.next().unwrap_or_default().as_bytes().to_vec();
    for piece in pieces {
        let (digits, rest) = piece.split_at_checked(2).ok_or_else(malformed)?;
        if !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
            return Err(malformed());
        }
        bytes.push(u8::from_str_radix(digits, 16).map_err(|_| malformed())?);
        bytes.extend_from_slice(rest.as_bytes());
    }
    String::from_utf8(bytes).map_err(|_| malformed())
}

fn given(text: &str) -> Result<Option<String>, Failure> {
    Ok(Some(decoded(text)?).filter(|text| !text.is_empty()))
}

/// The host and the port of `text`, such as `[::1]:5432`.
fn place(text: &str, kind: Kind) -> Result<(String, u16), Failure> {
    let (host, port) = if let Some(rest) = text.strip_prefix('[') {
        let (host, after) = rest.split_once(']').ok_or_else(no_host)?;
        let port = if after.is_empty() { None } else { Some(after.strip_prefix(':').ok_or_else(no_host)?) };
        (host, port)
    } else {
        text.split_once(':').map_or((text, None), |(host, port)| (host, Some(port)))
    };
    let host = given(host)?.unwrap_or_else(|| "localhost".into());
    // A path is the socket of a server of this machine, which has no TLS nor a name to check.
    if host.contains('/') {
        return Err(no_host());
    }
    let Some(port) = port.filter(|port| !port.is_empty()) else { return Ok((host, kind.port())) };
    let port = port.parse().ok().filter(|port| *port != 0);
    Ok((host, port.ok_or_else(|| wrong("has a port that is not a number up to 65535"))?))
}

/// Every mode that uses TLS checks the certificate, so the ones that only differ in that are the same.
fn tls_of(mode: &str) -> Option<Tls> {
    Some(match mode.to_ascii_lowercase().replace('_', "-").as_str() {
        "disable" | "disabled" => Tls::Off,
        "allow" | "prefer" | "preferred" => Tls::Prefer,
        "require" | "required" | "verify-ca" | "verify-full" | "verify-identity" => Tls::Require,
        _ => return None,
    })
}

impl Address {
    /// Reads an address.
    ///
    /// # Errors
    ///
    /// `ERR_SQL_DATABASE`, whose text has nothing of the address but the name of a parameter.
    pub fn parse(text: &str) -> Result<Self, Failure> {
        let unknown = || Failure::new(code::DATABASE, "the address of a database starts with postgres:// or mysql://");
        let (scheme, rest) = text.split_once("://").ok_or_else(unknown)?;
        let kind = Kind::of(scheme).ok_or_else(unknown)?;
        let rest = rest.split_once('#').map_or(rest, |(rest, _)| rest);
        let (rest, query) = rest.split_once('?').unwrap_or((rest, ""));
        let (authority, database) = rest.split_once('/').unwrap_or((rest, ""));
        let (who, place_text) = authority.rsplit_once('@').unwrap_or(("", authority));
        let (user, password) = who.split_once(':').map_or((who, None), |(user, password)| (user, Some(password)));
        let user = given(user)?.ok_or_else(|| wrong("has no user"))?;
        let (host, port) = place(place_text, kind)?;
        let mut address = Self {
            kind,
            host,
            port,
            user,
            password: password.map(decoded).transpose()?,
            database: given(database)?,
            parameters: Vec::new(),
            tls: None,
            connect_timeout: None,
        };
        for pair in query.split('&').filter(|pair| !pair.is_empty()) {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            address.set(decoded(name)?, decoded(value)?)?;
        }
        Ok(address)
    }

    fn set(&mut self, name: String, value: String) -> Result<(), Failure> {
        let no_value = |name: &str| wrong(&format!("has a value of {name} that there is not"));
        match name.as_str() {
            "sslmode" | "ssl-mode" => self.tls = Some(tls_of(&value).ok_or_else(|| no_value(&name))?),
            "connect_timeout" => {
                let seconds: u32 = value.parse().map_err(|_| no_value(&name))?;
                // Zero waits as long as it takes, as in the client of PostgreSQL.
                self.connect_timeout = (seconds != 0).then(|| Duration::from_secs(seconds.into()));
            }
            _ if self.kind == Kind::Postgres => self.parameters.push((name, value)),
            _ => {
                let message = format!("the address of a MySQL database has no parameter {name:?}");
                return Err(Failure::new(code::DATABASE, message));
            }
        }
        Ok(())
    }
}
