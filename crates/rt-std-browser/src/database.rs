//! The server of databases of the tests: a container of the image that the project names, which starts when
//! the first test asks for a database and ends with `rt test`.

use std::fs::{self, File};
use std::io::ErrorKind;
use std::net::{TcpStream, ToSocketAddrs as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use std::{env, thread};

/// The key of `rt.toml` with the image.
pub const KEY: &str = "test.database";
/// How long a container has to start, with its image to download.
const PATIENCE: Duration = Duration::from_secs(600);
const PAUSE: Duration = Duration::from_millis(100);
/// How long the server has to listen in one of the places where it may be, and what each try may take.
const LISTENING: Duration = Duration::from_secs(60);
const TRY: Duration = Duration::from_secs(1);
/// This machine, and the name that Docker Desktop gives the real one in its containers.
const HERE: &str = "127.0.0.1";
const DESKTOP: &str = "host.docker.internal";
/// What gives the addresses of a container in its networks, one in each line.
const ADDRESSES: &str = "{{range .NetworkSettings.Networks}}{{println .IPAddress}}{{end}}";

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

    /// Where the port of the container is, as `127.0.0.1:49153`. Docker publishes it in the machine where it runs, which is
    /// another one when `rt` runs in a container: there it is at the address of the container, or at that of the machine.
    fn place(&mut self, port: u16) -> Result<String, String> {
        let published = self.published(port)?;
        let start = Instant::now();
        while start.elapsed() < LISTENING {
            self.runs()?;
            let own: Vec<String> = self.addresses()?.iter().map(|address| format!("{address}:{port}")).collect();
            if let Some(place) = chosen(&format!("{HERE}:{published}"), &own, &format!("{DESKTOP}:{published}")) {
                return Ok(place);
            }
            thread::sleep(PAUSE);
        }
        Ok(format!("{HERE}:{published}"))
    }

    /// The port that Docker gives to that of the container.
    fn published(&mut self, port: u16) -> Result<String, String> {
        let start = Instant::now();
        while start.elapsed() < PATIENCE {
            self.runs()?;
            let told = self.ask(&["port", &self.name, &format!("{port}/tcp")])?;
            if let Some(port) = told.lines().find_map(|line| line.strip_prefix(HERE)?.strip_prefix(':')) {
                return Ok(port.to_owned());
            }
            thread::sleep(PAUSE);
        }
        Err(format!("the container of the database did not start in {} s", PATIENCE.as_secs()))
    }

    /// The addresses of the container in its networks.
    fn addresses(&self) -> Result<Vec<String>, String> {
        let told = self.ask(&["inspect", "--format", ADDRESSES, &self.name])?;
        Ok(told.split_whitespace().map(str::to_owned).collect())
    }

    /// What `docker` answers.
    fn ask(&self, arguments: &[&str]) -> Result<String, String> {
        let asked = Command::new(&self.docker).args(arguments).output();
        let told = asked.map_err(|error| format!("cannot run `{}`: {error}", self.docker.display()))?;
        Ok(String::from_utf8_lossy(&told.stdout).into_owned())
    }

    /// Whether the container has not ended; what it wrote when it has.
    fn runs(&mut self) -> Result<(), String> {
        if self.child.try_wait().is_ok_and(|status| status.is_some()) {
            let log = fs::read_to_string(&self.log).unwrap_or_default();
            return Err(format!("the container of the database ended\n{log}").trim_end().to_owned());
        }
        Ok(())
    }
}

/// Where the server takes connections now: at the port of this machine, at one of the container, or at that of the
/// machine of Docker Desktop. The last one takes them also while the server starts, and loses some when there are many: it
/// is only for who cannot reach the container, which refuses them until then.
fn chosen(here: &str, own: &[String], desktop: &str) -> Option<String> {
    let mut is_near = false;
    for place in [here].into_iter().chain(own.iter().map(String::as_str)) {
        match answer(place) {
            Some(Ok(())) => return Some(place.to_owned()),
            // Whoever refuses at the published port may be another machine than that of Docker.
            Some(Err(ErrorKind::ConnectionRefused)) => is_near |= place != here,
            _ => {}
        }
    }
    (!is_near && answer(desktop) == Some(Ok(()))).then(|| desktop.to_owned())
}

/// What a connection to `place`, a host and a port, gives: none when the host has no address.
fn answer(place: &str) -> Option<Result<(), ErrorKind>> {
    let address = place.to_socket_addrs().ok()?.next()?;
    Some(TcpStream::connect_timeout(&address, TRY).map(drop).map_err(|error| error.kind()))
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
    use std::net::TcpListener;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::{Path, PathBuf};
    use std::{env, fs, process};

    use super::{Command, Container, Kind, chosen};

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
        let server = TcpListener::bind("127.0.0.1:0").expect("a port");
        let port = server.local_addr().expect("its address").port();
        let code = format!("case $1 in run) exec sleep 60;; port) echo 0.0.0.0:1; echo 127.0.0.1:{port};; esac");
        let (folder, path) = docker("runs", &code);
        let container = Container::start(&path, "mariadb:12", "secret").expect("a container");
        assert_eq!(container.address(), format!("mysql://root:secret@127.0.0.1:{port}/mysql"));
        drop(container);
        let calls = fs::read_to_string(folder.join("calls")).expect("the calls");
        let run = "run --rm --name rt-test-secret --publish 127.0.0.1::3306 --env MARIADB_ROOT_PASSWORD mariadb:12";
        assert!(calls.lines().any(|line| line == run), "{calls}");
        assert!(calls.ends_with("rm --force --volumes rt-test-secret\n"), "{calls}");
        fs::remove_dir_all(folder).expect("removed");
    }

    #[test]
    fn a_container_beside_that_of_rt_is_at_its_own_address() {
        // The port that Docker publishes is in another machine: nobody listens at it here.
        let closed = TcpListener::bind("127.0.0.1:0").and_then(|free| free.local_addr()).expect("a port").port();
        let server = TcpListener::bind("127.0.0.1:0").expect("a port");
        let port = server.local_addr().expect("its address").port();
        let code =
            format!("case $1 in run) exec sleep 60;; port) echo 127.0.0.1:{closed};; inspect) echo 127.0.0.1;; esac");
        let (folder, path) = docker("beside", &code);
        let child = Command::new(&path).arg("run").spawn().expect("a program");
        let log = folder.join("log");
        let mut container = Container { child, docker: path, name: "beside".to_owned(), log, address: String::new() };
        assert_eq!(container.place(port), Ok(format!("127.0.0.1:{port}")));
        drop(container);
        fs::remove_dir_all(folder).expect("removed");
    }

    #[test]
    fn the_machine_of_docker_is_only_for_who_cannot_reach_the_container() {
        let server = TcpListener::bind("127.0.0.1:0").expect("a port");
        let desktop = server.local_addr().expect("its address").to_string();
        let closed = || {
            let free = TcpListener::bind("127.0.0.1:0").and_then(|free| free.local_addr());
            free.expect("a port").to_string()
        };
        // The container is there, and its server starts: the other place takes connections for it all the same.
        assert_eq!(chosen(&closed(), &[closed()], &desktop), None);
        assert_eq!(chosen(&closed(), &[], &desktop), Some(desktop.clone()));
        assert_eq!(chosen(&closed(), &["no.host.invalid:1".to_owned()], &desktop), Some(desktop.clone()));
        assert_eq!(chosen(&closed(), std::slice::from_ref(&desktop), &closed()), Some(desktop));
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
