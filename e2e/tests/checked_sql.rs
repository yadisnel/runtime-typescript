//! What `rt` says of a wrong query with the servers of `compose.yaml`: each `sql::` code with a program that has it, and
//! the same program once it is right.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use rt_e2e::toolchain::Toolchain;

/// The databases by the name of their folder, with their addresses.
const DATABASES: [(&str, &str); 4] = [
    ("postgres", "postgres://postgres:test@postgres/postgres"),
    ("mysql", "mysql://root:test@mysql/mysql?ssl-mode=disabled"),
    ("mariadb", "mariadb://root:test@mariadb/mysql?ssl-mode=disabled"),
    ("sqlite", "sqlite:app.db"),
];
const TABLE: &str =
    "create table users (id bigint not null primary key, name varchar(100) not null, email varchar(200));\n";
const RIGHT: &str = "await sql<{ id: i64; email: string | null }>`select id, email from users where name = ${name}`;";

static TOOLCHAIN: LazyLock<Toolchain> = LazyLock::new(|| Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR"))));

/// A project with a query and the address of its database.
struct Project {
    folder: PathBuf,
    address: &'static str,
}

impl Project {
    fn new((name, address): (&str, &'static str)) -> Self {
        // The tests run at once, each one with folders of its own.
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let own = format!("{name}-{}", MADE.fetch_add(1, Ordering::Relaxed));
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("checked-sql").join(own);
        let _ = fs::remove_dir_all(&folder);
        for inside in ["src", "migrations"] {
            fs::create_dir_all(folder.join(inside)).expect("a folder");
        }
        fs::write(folder.join("rt.toml"), "[package]\nname = \"checked\"\nversion = \"1.0.0\"\n")
            .expect("the manifest");
        fs::write(folder.join("migrations/0001_users.sql"), TABLE).expect("the migration");
        Self { folder, address }
    }

    /// Leaves `body` in the function of the program, which takes an `id` and a `name`.
    fn write(&self, body: &str) {
        let main = format!(
            "import {{ sql }} from \"rt:sql\";\n\nexport async function run(id: i64, name: string): Promise<void> {{\n  \
             {body}\n  console.log(id, name);\n}}\n"
        );
        fs::write(self.folder.join("src/main.ts"), main).expect("the program");
    }

    fn run(&self, command: &mut Command) -> (Option<i32>, String) {
        let output = command.current_dir(&self.folder).output().expect("rt runs");
        (output.status.code(), String::from_utf8_lossy(&output.stderr).into_owned())
    }

    fn check(&self) -> (Option<i32>, String) {
        self.run(TOOLCHAIN.rt().arg("check"))
    }

    fn prepare(&self) -> (Option<i32>, String) {
        self.run(TOOLCHAIN.rt().args(["sql", "prepare", "--database", self.address]))
    }

    /// Writes the records of `body`, which the database takes.
    fn prepared(&self, body: &str) {
        self.write(body);
        let (code, told) = self.prepare();
        assert_eq!(code, Some(0), "{}: {body}\n{told}", self.address);
    }

    /// The outcome of a command has `code` and `words`.
    fn refused(&self, (exit, told): (Option<i32>, String), code: &str, words: &str) {
        let is_told = told.contains(&format!("error[sql::{code}]")) && told.contains(words);
        assert!(exit == Some(1) && is_told, "{}: {code} {words}\n{told}", self.address);
    }

    /// The program is right for `rt check`.
    fn accepted(&self) {
        let (code, told) = self.check();
        assert_eq!(code, Some(0), "{}\n{told}", self.address);
    }
}

#[test]
fn a_query_that_is_not_safe_needs_no_database() {
    for database in DATABASES {
        let project = Project::new(database);
        project.write("await sql(\"select id from users where name = \" + name);");
        project.refused(project.check(), "concatenation", "src/main.ts:4:9");
        project.write("await sql`select id from users where name = '${name}'`;");
        project.refused(project.check(), "quoted-parameter", "src/main.ts:4:");
        project.write("await sql`select id from users where name = ${name}`;");
        project.accepted();
    }
}

#[test]
fn each_database_refuses_what_it_does_not_have() {
    for database in DATABASES {
        let project = Project::new(database);
        for wrong in ["select nmae from users where id = ${id}", "select id from people where id = ${id}"] {
            project.write(&format!("await sql`{wrong}`;"));
            project.refused(project.prepare(), "unknown-column", "src/main.ts:4:9");
        }
        project.write("await sql`selec id from users where id = ${id}`;");
        project.refused(project.prepare(), "refused", "src/main.ts:4:9");
        assert!(!project.folder.join(".rt/sql/migrations").exists(), "a wrong query leaves no record");
        project.prepared("await sql`select id from users where id = ${id}`;");
        project.accepted();
    }
}

#[test]
fn the_records_of_each_database_check_the_rows() {
    for database in DATABASES {
        let project = Project::new(database);
        for (row, words) in [
            ("{ id: i64 }", "lacks `email`"),
            ("{ id: i64; email: string }", "`email` can be null"),
            ("{ id: string; email: string | null }", "The column `id` is"),
            ("{ id: i64; email: string | null; age: i32 }", "no column `age`"),
        ] {
            project.prepared(&RIGHT.replace("{ id: i64; email: string | null }", row));
            project.refused(project.check(), "row-mismatch", words);
        }
        project.prepared(RIGHT);
        project.accepted();
        project.write(&RIGHT.replace("where name", "where email"));
        project.refused(project.check(), "not-prepared", "src/main.ts:4:9");
    }
}

#[test]
fn a_parameter_is_checked_where_the_database_says_its_type() {
    for database in DATABASES {
        let project = Project::new(database);
        project.prepared("await sql`select id from users where id = ${name}`;");
        if database.0 == "postgres" {
            project.refused(project.check(), "param-type", "parameter 1 is `string`, and the query wants `bigint`");
        } else {
            project.accepted();
        }
        project.prepared("await sql`select id from users where id = ${id}`;");
        project.accepted();
    }
}
