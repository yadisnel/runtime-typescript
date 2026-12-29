//! The scratch database of `rt sql` in a server of PostgreSQL or MySQL (036 FR-012): it is made for one run of the
//! command, and it goes away at its end.

use std::process;
use std::time::{SystemTime, UNIX_EPOCH};

use rt_std_net::ClientOptions;
use rt_std_sql::address::Address;
use rt_std_sql::client::Client;
use rt_std_sql::dialect::Description;
use rt_std_sql::failure::Failure;
use rt_std_sql::mysql::types::name_of;
use rt_std_sql::network::Remote;
use rt_std_sql::value::Value;
use rtc_sql::kinds::Dialect;
use rtc_sql::scratch::Refused;
use rtc_sql::servers::{Connection, Described, Shape};

/// The states of a query with a table, a column or a schema that there is not, of PostgreSQL and of MySQL.
const UNKNOWN: [&str; 5] = ["42P01", "42703", "3F000", "42S02", "42S22"];

/// A database that nobody else uses, and the connection that made it.
pub(super) struct Database {
    owner: Client,
    name: String,
    dialect: Dialect,
}

/// The connection to a [`Database`].
pub(super) struct Session(Client);

/// The byte of `text` in the place that a server gives, which counts characters from 1.
fn offset(text: &str, position: i64) -> Option<usize> {
    let place = usize::try_from(position).ok()?.checked_sub(1)?;
    text.char_indices().nth(place).map(|(at, _)| at)
}

fn refused(failure: Failure, text: &str) -> Refused {
    let is_unknown = UNKNOWN.contains(&failure.sql_state.as_str());
    Refused { offset: offset(text, failure.position), message: failure.message, is_unknown }
}

/// The name of a database of this run, which no other one has.
fn name() -> String {
    let time = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    format!("rt_scratch_{}_{time:x}", process::id())
}

impl Database {
    /// Makes a database in the server of `address`, and connects to it.
    pub(super) fn create(address: &str, dialect: Dialect) -> Result<(Self, Session), Failure> {
        let address = Address::parse(address)?;
        let remote =
            |database| Remote { address: Address { database, ..address.clone() }, tls: ClientOptions::default() };
        let mut owner = Client::open(&remote(address.database.clone()))?;
        let name = name();
        // The other template of PostgreSQL can have tables of its own.
        let from = if dialect == Dialect::Postgres { " template template0" } else { "" };
        owner.script(&format!("create database {name}{from}"))?;
        let made = Self { owner, name, dialect };
        match Client::open(&remote(Some(made.name.clone()))) {
            Ok(client) => Ok((made, Session(client))),
            Err(failure) => {
                made.remove()?;
                Err(failure)
            }
        }
    }

    /// Takes the database away, whose session has ended.
    pub(super) fn remove(mut self) -> Result<(), Failure> {
        // The server may not know yet that the session ended.
        let force = if self.dialect == Dialect::Postgres { " with (force)" } else { "" };
        let removed = self.owner.script(&format!("drop database {}{force}", self.name));
        self.owner.close();
        removed.map_err(|failure| Failure {
            message: format!("the database `{}` is still in the server: {}", self.name, failure.message),
            ..failure
        })
    }
}

impl Session {
    pub(super) fn close(self) {
        self.0.close();
    }
}

fn text(value: Value) -> String {
    match value {
        Value::Text(text) => text,
        Value::Bytes(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        _ => String::new(),
    }
}

impl Connection for &mut Session {
    fn script(&mut self, text: &str) -> Result<(), Refused> {
        self.0.script(text).map_err(|failure| refused(failure, text))
    }

    fn describe(&mut self, text: &str) -> Result<Described, Refused> {
        Ok(match self.0.describe(text).map_err(|failure| refused(failure, text))? {
            Description::Postgres(statement) => Described {
                parameters: statement.parameters.clone(),
                columns: statement
                    .columns
                    .iter()
                    .map(|one| Shape::Postgres(one.name.clone(), one.kind, one.table, one.place))
                    .collect(),
            },
            Description::MySql(parameters, columns) => Described {
                parameters: vec![0; parameters],
                columns: columns
                    .into_iter()
                    .map(|one| Shape::MySql(one.name.clone(), name_of(&one), one.is_nullable))
                    .collect(),
            },
        })
    }

    fn rows(&mut self, query: &str) -> Result<Vec<Vec<String>>, Refused> {
        let rows = self.0.rows(query).map_err(|failure| refused(failure, query))?;
        Ok(rows.into_iter().map(|row| row.into_iter().map(text).collect()).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::{Failure, offset, refused};

    #[test]
    fn a_position_counts_characters_and_an_offset_counts_bytes() {
        assert_eq!(offset("select 'ñ', a", 13), Some(13));
        assert_eq!(offset("select a", 8), Some(7));
        assert_eq!((offset("select a", 0), offset("select a", 9)), (None, None));
    }

    #[test]
    fn a_table_that_there_is_not_is_unknown() {
        for (state, is_unknown) in [("42P01", true), ("42S22", true), ("42601", false)] {
            let failure = Failure { sql_state: state.into(), message: "no".into(), ..Failure::default() };
            assert_eq!(refused(failure, "select a").is_unknown, is_unknown, "{state}");
        }
    }
}
