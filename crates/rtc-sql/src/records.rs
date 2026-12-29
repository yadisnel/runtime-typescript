//! The records of the queries, one file of JSON each, as `rt sql prepare` writes them.

use std::collections::BTreeMap;
use std::fmt::{self, Write as _};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use rt_json_core::{Object, Value, parse};

use crate::kinds::Dialect;
use crate::queries::{Piece, text_of};

/// The folder of the records in a project.
pub const FOLDER: &str = ".rt/sql";
/// The file in it with the hash of the migrations.
const MIGRATIONS: &str = "migrations";
/// The number of the format, which a reader checks.
const FORMAT: i64 = 1;
/// How many characters of the hash name a file. They are 128 bits.
const NAME_LENGTH: usize = 32;

/// A column of a result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    /// Its name.
    pub name: String,
    /// The name of its type in the database, or nothing for an expression of SQLite.
    pub kind: String,
    /// Whether it can be `NULL`, as far as the database says.
    pub is_nullable: bool,
}

/// What a database says of a query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// The text of the query, with the parameters of its database.
    pub text: String,
    /// The database.
    pub dialect: Dialect,
    /// Its version.
    pub version: String,
    /// The names of the types of the parameters, or nothing where the database does not say it.
    pub parameters: Vec<String>,
    /// The columns of the rows.
    pub columns: Vec<Column>,
}

/// Why a record cannot be used.
#[derive(Debug)]
pub enum Error {
    /// The file or the folder cannot be read or written.
    Io(PathBuf, io::Error),
    /// The file is not a record.
    Malformed(PathBuf),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(path, error) => write!(f, "cannot use `{}`: {error}", path.display()),
            Self::Malformed(path) => {
                write!(f, "`{}` is not a record of `rt sql prepare`, which writes it again", path.display())
            }
        }
    }
}

impl std::error::Error for Error {}

/// The name of the record of a query, from its text and its database (FR-013).
#[must_use]
pub fn name_of(dialect: Dialect, text: &str) -> String {
    let hash = rt_blake3::hash(format!("{}\0{text}", dialect.name()).as_bytes());
    let mut name = String::new();
    for byte in &hash[..NAME_LENGTH / 2] {
        let _ = write!(name, "{byte:02x}");
    }
    name
}

impl Record {
    /// Its name.
    #[must_use]
    pub fn name(&self) -> String {
        name_of(self.dialect, &self.text)
    }

    /// Its file, with a line for each part so that a change is easy to read.
    #[must_use]
    pub fn to_json(&self) -> String {
        let text = |text: &str| rt_json_core::to_string(&Value::from(text)).unwrap_or_default();
        let column = |column: &Column| {
            let Column { name, kind, is_nullable } = column;
            format!("    {{ \"name\": {}, \"type\": {}, \"nullable\": {is_nullable} }}", text(name), text(kind))
        };
        let list = |items: Vec<String>| {
            if items.is_empty() { "[]".to_owned() } else { format!("[\n{}\n  ]", items.join(",\n")) }
        };
        let parameters = self.parameters.iter().map(|kind| format!("    {}", text(kind))).collect();
        let parts = [
            ("format", FORMAT.to_string()),
            ("database", text(self.dialect.name())),
            ("version", text(&self.version)),
            ("query", text(&self.text)),
            ("parameters", list(parameters)),
            ("columns", list(self.columns.iter().map(column).collect())),
        ];
        let parts = parts.map(|(name, value)| format!("  \"{name}\": {value}"));
        format!("{{\n{}\n}}\n", parts.join(",\n"))
    }

    /// Reads the file of a record, or nothing when it is of another form.
    #[must_use]
    pub fn from_json(json: &[u8]) -> Option<Self> {
        let value = parse(json).ok()?;
        let object = value.as_object().filter(|object| object.get("format").and_then(Value::as_i64) == Some(FORMAT))?;
        let text = |object: &Object, name: &str| object.get(name)?.as_str().map(str::to_owned);
        let list = |name: &str| object.get(name)?.as_array();
        let column = |value: &Value| {
            let object = value.as_object()?;
            let is_nullable = object.get("nullable")?.as_bool()?;
            Some(Column { name: text(object, "name")?, kind: text(object, "type")?, is_nullable })
        };
        Some(Self {
            text: text(object, "query")?,
            dialect: Dialect::of(&text(object, "database")?)?,
            version: text(object, "version")?,
            parameters: list("parameters")?
                .iter()
                .map(|kind| kind.as_str().map(str::to_owned))
                .collect::<Option<_>>()?,
            columns: list("columns")?.iter().map(column).collect::<Option<_>>()?,
        })
    }
}

/// The records of a project, by their names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Records(BTreeMap<String, Record>);

impl Records {
    /// Reads those of a project, which are none when it has no folder for them.
    ///
    /// # Errors
    ///
    /// [`Error`]
    pub fn read(project: &Path) -> Result<Self, Error> {
        let folder = project.join(FOLDER);
        let entries = match fs::read_dir(&folder) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            entries => entries.map_err(|error| Error::Io(folder.clone(), error))?,
        };
        let mut records = Self::default();
        for entry in entries {
            let path = entry.map_err(|error| Error::Io(folder.clone(), error))?.path();
            if path.extension().is_none_or(|extension| extension != "json") {
                continue;
            }
            let json = fs::read(&path).map_err(|error| Error::Io(path.clone(), error))?;
            let record =
                Record::from_json(&json).filter(|record| path.file_stem().is_some_and(|stem| *stem == *record.name()));
            records.add(record.ok_or(Error::Malformed(path))?);
        }
        Ok(records)
    }

    /// Adds a record, in the place of the one of the same query.
    pub fn add(&mut self, record: Record) {
        self.0.insert(record.name(), record);
    }

    /// Whether there is none, as in a project that does not use them.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The record of a query in any of the databases.
    #[must_use]
    pub fn find(&self, text: &str) -> Option<&Record> {
        Dialect::ALL.into_iter().find_map(|dialect| self.0.get(&name_of(dialect, text)))
    }

    /// The record of a query in pieces, whose text is another one in each database.
    #[must_use]
    pub fn of(&self, pieces: &[Piece]) -> Option<&Record> {
        Dialect::ALL.into_iter().find_map(|dialect| self.0.get(&name_of(dialect, &text_of(pieces, dialect))))
    }

    /// The hash of the migrations that the records of a project are of; empty when it has none.
    ///
    /// # Errors
    ///
    /// [`Error`]
    pub fn migrations(project: &Path) -> Result<String, Error> {
        let path = project.join(FOLDER).join(MIGRATIONS);
        match fs::read_to_string(&path) {
            Ok(hash) => Ok(hash.trim_end().to_owned()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
            Err(error) => Err(Error::Io(path, error)),
        }
    }

    /// The records in the order of their names.
    pub fn iter(&self) -> impl Iterator<Item = &Record> {
        self.0.values()
    }

    /// Writes them all, with the hash of the migrations that they are of, and removes the files of the queries that the program does not have any more. Gives how many
    /// files changed.
    ///
    /// # Errors
    ///
    /// [`Error`]
    pub fn write(&self, project: &Path, migrations: &str) -> Result<usize, Error> {
        let folder = project.join(FOLDER);
        let failed = |path: &Path| {
            let path = path.to_path_buf();
            move |error| Error::Io(path, error)
        };
        fs::create_dir_all(&folder).map_err(failed(&folder))?;
        let mut changed = 0;
        for entry in fs::read_dir(&folder).map_err(failed(&folder))? {
            let path = entry.map_err(failed(&folder))?.path();
            let name = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or_default();
            // Only the names that this gives are of this.
            let is_one = name.len() == NAME_LENGTH && path.extension().is_some_and(|extension| extension == "json");
            if is_one && !self.0.contains_key(name) {
                fs::remove_file(&path).map_err(failed(&path))?;
                changed += 1;
            }
        }
        let of_records = self.0.iter().map(|(name, record)| (format!("{name}.json"), record.to_json()));
        for (name, json) in of_records.chain([(MIGRATIONS.to_owned(), format!("{migrations}\n"))]) {
            let path = folder.join(name);
            if fs::read(&path).is_ok_and(|there| there == json.as_bytes()) {
                continue;
            }
            fs::write(&path, json).map_err(failed(&path))?;
            changed += 1;
        }
        Ok(changed)
    }
}
