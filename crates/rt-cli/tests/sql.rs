//! `rt sql` in a project of SQLite, and what the records give to `rt check` (036 story 4).

mod support;

use std::fs;
use std::path::Path;

use rtc_sql::kinds::Dialect;
use rtc_sql::records::{Record, Records};
use support::{MANIFEST, Project, Ran};

const TABLE: &str = "create table users (id integer primary key, name text not null, email text);\n";

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("a folder");
    for entry in fs::read_dir(from).expect("a folder of the library") {
        let path = entry.expect("an entry").path();
        let target = to.join(path.file_name().expect("a name"));
        if path.is_dir() {
            copy(&path, &target);
        } else {
            fs::copy(&path, &target).expect("a file");
        }
    }
}

/// Puts `rt` in the project with the standard library, where [`Project::rt`] looks for them.
fn install(project: &Project) {
    let bin = project.0.join("toolchain/bin");
    fs::create_dir_all(&bin).expect("a folder");
    fs::copy(env!("CARGO_BIN_EXE_rt"), bin.join("rt")).expect("rt");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std"), &project.0.join("toolchain/std"));
}

/// A project of SQLite whose program is `body` in a function that takes an `id`.
fn project(body: &str) -> Project {
    let main = format!(
        "import {{ sql }} from \"rt:sql\";\n\nexport async function run(id: i64, name: string): Promise<void> {{\n  \
         {body}\n  console.log(id, name);\n}}\n"
    );
    let project = Project::app(&[("src/main.ts", main.as_str()), ("migrations/0001_users.sql", TABLE)]);
    project.write("rt.toml", format!("{MANIFEST}\n[database]\nurl = \"sqlite:app.db\"\n").as_bytes());
    install(&project);
    project
}

fn records(project: &Project) -> Vec<String> {
    let entries = fs::read_dir(project.0.join(".rt/sql")).into_iter().flatten().flatten();
    let records = entries.filter(|entry| entry.path().extension().is_some_and(|extension| extension == "json"));
    records.map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()
}

#[test]
fn the_records_check_the_queries_without_a_database() {
    let project =
        project("await sql<{ id: i64; email: string | null }>`select id, email from users where id = ${id}`;");
    assert_eq!(project.rt("check").code, 0, "without records nothing is checked");
    let ran = project.rt("sql prepare");
    assert_eq!(ran, Ran::new(0, "", "prepared 1 query: 2 files changed\n"));
    assert_eq!(records(&project).len(), 1);
    assert_eq!(project.rt("sql prepare").err, "prepared 1 query: 0 files changed\n");
    assert_eq!(project.rt("check").code, 0);
    assert_eq!(project.rt("sql prepare --check").code, 0);
    project.write("migrations/0002_more.sql", b"create table posts (id integer primary key);\n");
    let ran = project.rt("sql prepare --check");
    assert!(ran.code == 1 && ran.err.contains("the migrations changed"), "{}", ran.err);
}

#[test]
fn a_wrong_row_type_does_not_pass() {
    for (row, message) in [
        ("{ id: i64 }", "lacks `email`"),
        ("{ id: i64; email: string }", "can be null"),
        ("{ id: string; email: string | null }", "`id` is `INTEGER`"),
        ("{ id: i64; email: string | null; age: i32 }", "no column `age`"),
    ] {
        let project = project(&format!("await sql<{row}>`select id, email from users where name = ${{name}}`;"));
        assert_eq!(project.rt("sql prepare").code, 0, "{row}");
        let ran = project.rt("check");
        assert!(ran.code == 1 && ran.err.contains("error[sql::row-mismatch]"), "{}", ran.err);
        assert!(ran.err.contains(message), "{}", ran.err);
        // The records can be written again while the program is wrong.
        assert_eq!(project.rt("sql prepare").code, 0, "{row}");
    }
}

#[test]
fn a_query_without_a_type_has_that_of_its_record() {
    let body = "const users = await sql`select id, name, email from users where id = ${id}`;\n  \
                const user = users[0];\n  if (user === undefined) {\n    return;\n  }\n  \
                const first: i64 = user.id;\n  const mail: string = user.email;\n  console.log(first, mail);";
    let project = project(body);
    assert!(project.rt("check").err.contains("does not exist on type 'void'"), "without a record there are no fields");
    assert_eq!(project.rt("sql prepare").code, 0, "the errors of the types do not stop it");
    let ran = project.rt("check");
    assert!(
        ran.code == 1 && ran.err.contains("Type 'string | null' is not assignable to type 'string'"),
        "{}",
        ran.err
    );
    assert_eq!(ran.err.matches("error[").count(), 1, "{}", ran.err);
}

#[test]
fn a_query_that_changes_needs_its_record() {
    let project = project("await sql`update users set name = ${name} where id = ${id}`;");
    assert_eq!(project.rt("sql prepare").code, 0);
    let main = fs::read_to_string(project.0.join("src/main.ts")).expect("the program");
    project.write("src/main.ts", main.replace("set name", "set email").as_bytes());
    let ran = project.rt("check");
    assert!(ran.code == 1 && ran.err.contains("error[sql::not-prepared]"), "{}", ran.err);
    assert!(project.rt("sql prepare --check").err.contains("a query has no record"));
    let before = records(&project);
    assert_eq!(project.rt("sql prepare").code, 0);
    let after = records(&project);
    assert!(after.len() == 1 && after != before, "the record of the old query goes away");
}

#[test]
fn the_database_refuses_what_it_does_not_have() {
    let project = project("await sql`select nmae from users where id = ${id}`;\n  await sql`selec ${name}`;");
    let ran = project.rt("sql prepare");
    assert!(ran.code == 1 && ran.err.contains("error[sql::unknown-column]"), "{}", ran.err);
    assert!(ran.err.contains("no such column: nmae") && ran.err.contains("src/main.ts:4:9"), "{}", ran.err);
    assert!(ran.err.contains("error[sql::refused]"), "{}", ran.err);
    assert_eq!(records(&project), [""; 0]);
}

#[test]
fn a_parameter_has_the_type_of_its_column() {
    let project = project("await sql`select id from users where id = ${name}`;");
    // SQLite takes any value, so the record is one of PostgreSQL.
    let record = Record {
        text: "select id from users where id = $1".to_owned(),
        dialect: Dialect::Postgres,
        version: "17.0".to_owned(),
        parameters: vec!["bigint".to_owned()],
        columns: Vec::new(),
    };
    let mut records = Records::default();
    records.add(record);
    records.write(&project.0, "").expect("the record");
    let ran = project.rt("check");
    assert!(ran.code == 1 && ran.err.contains("error[sql::param-type]"), "{}", ran.err);
    assert!(ran.err.contains("parameter 1 is `string`, and the query wants `bigint`"), "{}", ran.err);
}

#[test]
fn a_query_in_pieces_is_the_one_that_runs() {
    let project = project(
        "const byName = sql.fragment`order by ${sql.id(\"name\")}`;\n  \
         await sql`select id from users where id in ${sql.in([id])} ${byName}`;\n  \
         const user = { name, email: name };\n  \
         await sql`insert into users (name, email) ${sql.values([user], [\"name\", \"email\"])}`;",
    );
    let ran = project.rt("sql prepare");
    assert_eq!(ran.code, 0, "{}", ran.err);
    let texts: String = records(&project)
        .iter()
        .map(|name| fs::read_to_string(project.0.join(".rt/sql").join(name)).expect("a record"))
        .collect();
    assert!(texts.contains(r#"where id in (?) order by \"name\""#), "{texts}");
    assert!(texts.contains("insert into users (name, email) values (?, ?)"), "{texts}");
}

#[test]
fn the_tables_have_types() {
    let project = project("await sql`select id from users where id = ${id}`;");
    assert_eq!(project.rt("sql schema --out src/db/schema.ts"), Ran::new(0, "", "wrote `src/db/schema.ts`\n"));
    let types = fs::read_to_string(project.0.join("src/db/schema.ts")).expect("the types");
    assert_eq!(types, project.rt("sql schema").out);
    assert!(types.contains("export interface Users {\n  id: i64;\n  name: string;\n  email: string | null;\n}\n"));
    assert_eq!(project.rt("check src/db/schema.ts").code, 0);
}

#[test]
fn a_migration_has_two_files() {
    let project = project("await sql`select id from users where id = ${id}`;");
    let ran = project.rt("sql new add-posts");
    assert!(ran.err.starts_with("created `migrations/0002_add-posts.sql` and `migrations/0002_add-posts.down.sql`"));
    assert_eq!(project.rt("sql diff age").code, 1, "there is no `schema.sql`");
    project.write("schema.sql", TABLE.as_bytes());
    assert_eq!(project.rt("sql diff age").err, "the migrations already give `schema.sql`\n");
    project.write("schema.sql", TABLE.replace("email text", "email text, age integer").as_bytes());
    assert_eq!(project.rt("sql diff age").code, 0);
    let read = |name: &str| fs::read_to_string(project.0.join("migrations").join(name)).expect("a migration");
    assert_eq!(read("0003_age.sql"), "alter table \"users\" add column age integer;\n");
    assert!(read("0003_age.down.sql").contains("rename to \"users\";"));
    assert_eq!(project.rt("sql diff age").err, "the migrations already give `schema.sql`\n");
}

#[test]
fn an_unknown_action_or_database_is_told() {
    let project = project("await sql`select id from users where id = ${id}`;");
    for line in ["sql", "sql drop", "sql new", "sql new a/b", "sql prepare more"] {
        assert_eq!(project.rt(line).code, 2, "{line}");
    }
    let ran = project.rt("sql prepare --database mongo://ada:hunter2@host/db");
    assert!(ran.code == 78 && !ran.err.contains("hunter2"), "{}", ran.err);
    project.write("migrations/0002_bad.sql", b"create tabl x;");
    let ran = project.rt("sql prepare");
    assert!(ran.code == 1 && ran.err.contains("`migrations/0002_bad.sql`"), "{}", ran.err);
}
