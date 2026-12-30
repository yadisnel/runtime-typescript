//! The server of databases of the tests (055 FR-005): a container of the image that the project names, which starts when
//! the first test asks for a database and ends with `rt test`.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use std::{env, thread};

/// The key of `rt.toml` with the image.
pub const KEY: &str = "test.database";
/// How long a container has to start, with its image to download.
const PATIENCE: Duration = Duration::from_secs(600);
const PAUSE: Duration = Duration::from_millis(100);

/// A kind of server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Postgres,
    MySql,
    MariaDb,
}

impl Kind {
    /// The kind of an image, by the name of its repository.
    fn of(image: &str) -> Option<Self> {
        let path = image.split('@').next().unwrap_or(image);
        let last = path.rsplit('/').next().unwrap_or(path);
        let name = last.split(':').next().unwrap_or(last);
        let has = |words: &[&str]| words.iter().any(|word| name.contains(word));
        if has(&["postg", "pgvector", "timescaledb"]) {
            Some(Self::Postgres)
        } else if has(&["mariadb"]) {
            Some(Self::MariaDb)
        } else {
            has(&["mysql", "percona"]).then_some(Self::MySql)
        }
    }

    const fn port(self) -> u16 {
        match self {
            Self::Postgres => 5432,
            Self::MySql | Self::MariaDb => 3306,
        }
    }

    /// The variable of the image with the password of who may do everything.
    const fn variable(self) -> &'static str {
        match self {
            Self::Postgres => "POSTGRES_PASSWORD",
            Self::MySql => "MYSQL_ROOT_PASSWORD",
            Self::MariaDb => "MARIADB_ROOT_PASSWORD",
        }
    }

    /// The address of the database that every server has.
    fn address(self, password: &str, place: &str) -> String {
        match self {
            Self::Postgres => format!("postgres://postgres:{password}@{place}/postgres"),
            Self::MySql | Self::MariaDb => format!("mysql://root:{password}@{place}/mysql"),
        }
    }
}

/// A container that runs. It ends when this value does.
#[derive(Debug)]
pub struct Container {
    child: Child,
    docker: PathBuf,
    name: String,
    log: PathBuf,
    address: String,
}

impl Container {
    /// Starts a container of `image` with the program `docker`. `word` is in its name, and is the password.
    ///
    /// # Errors
    ///
    /// What to do when there is no image, or why the container did not start.
    pub fn start(docker: &Path, image: &str, word: &str) -> Result<Self, String> {
        if image.is_empty() {
            return Err(format!("`{KEY}` of rt.toml has the image of the database, such as \"postgres:18\""));
        }
        let Some(kind) = Kind::of(image) else {
            return Err(format!("`{image}` is no image of PostgreSQL, MySQL or MariaDB"));
        };
        let cannot = |error: std::io::Error| format!("cannot run `{}`: {error}", docker.display());
        let name = format!("rt-test-{word}");
        let log = env::temp_dir().join(format!("{name}.log"));
        let output = File::create(&log).map_err(cannot)?;
        let errors = output.try_clone().map_err(cannot)?;
        let mut command = Command::new(docker);
        // It stays in the group of this process, so that what stops `rt test` in a terminal stops it too.
        command.args(["run", "--rm", "--name", &name, "--publish", &format!("127.0.0.1::{}", kind.port())]);
        // The value of the variable is not in the list of the processes of the machine.
        command.args(["--env", kind.variable(), image]).env(kind.variable(), word);
        let child = command.stdin(Stdio::null()).stdout(output).stderr(errors).spawn().map_err(cannot)?;
        let mut container = Self { child, docker: docker.to_owned(), name, log, address: String::new() };
        let place = container.place(kind.port())?;
        container.address = kind.address(word, &place);
        Ok(container)
    }

    /// The address of a database of the server, for who may make others. The server may not answer yet.
    #[must_use]
    pub fn address(&self) -> &str {
        &self.address
    }

    /// The port of this machine that is that of the container, as `127.0.0.1:49153`.
    fn place(&mut self, port: u16) -> Result<String, String> {
        let start = Instant::now();
        while start.elapsed() < PATIENCE {
            if self.child.try_wait().is_ok_and(|status| status.is_some()) {
                let log = fs::read_to_string(&self.log).unwrap_or_default();
                return Err(format!("the container of the database ended\n{log}").trim_end().to_owned());
            }
            let asked = Command::new(&self.docker).args(["port", &self.name, &format!("{port}/tcp")]).output();
            let told = asked.map_err(|error| format!("cannot run `{}`: {error}", self.docker.display()))?;
            let told = String::from_utf8_lossy(&told.stdout).into_owned();
            if let Some(place) = told.lines().find(|line| line.starts_with("127.0.0.1:")) {
                return Ok(place.to_owned());
            }
            thread::sleep(PAUSE);
        }
        Err(format!("the container of the database did not start in {} s", PATIENCE.as_secs()))
    }
}

impl Drop for Container {
    fn drop(&mut self) {
        // One that has ended already gives an error, and there is nothing else to do.
        let mut remove = Command::new(&self.docker);
        remove.args(["rm", "--force", "--volumes", &self.name]);
        let _ = remove.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_file(&self.log);
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::{Path, PathBuf};
    use std::{env, fs, process};

    use super::{Container, Kind};

    /// A folder with a program that does what `code` says, in place of `docker`. It notes its arguments in `calls`.
    fn docker(name: &str, code: &str) -> (PathBuf, PathBuf) {
        let folder = env::temp_dir().join(format!("rt-docker-{}-{name}", process::id()));
        fs::create_dir_all(&folder).expect("a folder");
        let path = folder.join("docker");
        let calls = folder.join("calls").display().to_string();
        fs::write(&path, format!("#!/bin/sh\necho \"$@\" >> '{calls}'\n{code}\n")).expect("a program");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("a program that runs");
        (folder, path)
    }

    #[test]
    fn the_name_of_an_image_says_its_kind() {
        let kinds = [
            ("postgres:18", Some(Kind::Postgres)),
            ("registry.example.com:5000/postgis/postgis:18-3.6", Some(Kind::Postgres)),
            ("pgvector/pgvector@sha256:00", Some(Kind::Postgres)),
            ("mysql", Some(Kind::MySql)),
            ("mariadb:12", Some(Kind::MariaDb)),
            ("mysql/redis:8", None),
        ];
        for (image, kind) in kinds {
            assert_eq!(Kind::of(image), kind, "{image}");
        }
    }

    #[test]
    fn a_container_has_an_address_and_ends_with_its_value() {
        let code = "case $1 in run) exec sleep 60;; port) echo 0.0.0.0:1; echo 127.0.0.1:4321;; esac";
        let (folder, path) = docker("runs", code);
        let container = Container::start(&path, "mariadb:12", "secret").expect("a container");
        assert_eq!(container.address(), "mysql://root:secret@127.0.0.1:4321/mysql");
        drop(container);
        let calls = fs::read_to_string(folder.join("calls")).expect("the calls");
        let run = "run --rm --name rt-test-secret --publish 127.0.0.1::3306 --env MARIADB_ROOT_PASSWORD mariadb:12";
        assert!(calls.lines().any(|line| line == run), "{calls}");
        assert!(calls.ends_with("rm --force --volumes rt-test-secret\n"), "{calls}");
        fs::remove_dir_all(folder).expect("removed");
    }

    #[test]
    fn a_container_that_does_not_start_says_why() {
        let (folder, path) = docker("ends", "case $1 in run) echo no such image; exit 125;; esac");
        let error = Container::start(&path, "postgres:none", "ends").expect_err("no container");
        assert_eq!(error, "the container of the database ended\nno such image");
        fs::remove_dir_all(folder).expect("removed");
        let of = |image: &str| Container::start(Path::new("/no/docker"), image, "x").expect_err("no container");
        assert_eq!(of(""), "`test.database` of rt.toml has the image of the database, such as \"postgres:18\"");
        assert_eq!(of("redis:8"), "`redis:8` is no image of PostgreSQL, MySQL or MariaDB");
        assert!(of("postgres").starts_with("cannot run `/no/docker`: "));
    }
}
