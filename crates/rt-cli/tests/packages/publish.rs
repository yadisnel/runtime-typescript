//! `rt publish`, `rt yank`, `rt login` and `rt logout` against a registry of this machine.

use std::collections::VecDeque;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::process::Command;
use std::sync::{Arc, Mutex};

use crate::support::{Project, Ran};
use rt_pkg::archive::{checksum, unpack};
use rt_pkg_test::{Answer, Asked, Registry, manifest, serve};

/// A registry that gives these answers in their order, and what it was asked.
struct Desk {
    address: String,
    asked: Arc<Mutex<Vec<Asked>>>,
}

fn json(status: u16, text: &str) -> Answer {
    (status, vec!["Content-Type: application/json".to_owned()], text.as_bytes().to_vec())
}

fn desk(answers: Vec<Answer>) -> Desk {
    let (asked, answers) = (Arc::new(Mutex::new(Vec::new())), Mutex::new(VecDeque::from(answers)));
    let kept = Arc::clone(&asked);
    let address = serve(move |one| {
        kept.lock().expect("the list").push(one.clone());
        // What was uploaded is received whole.
        let received = || json(202, &format!("{{\"checksum\":\"{}\"}}", checksum(&one.body)));
        answers.lock().expect("the answers").pop_front().unwrap_or_else(received)
    });
    Desk { address, asked }
}

impl Desk {
    fn asked(&self) -> Vec<Asked> {
        self.asked.lock().expect("the list").clone()
    }

    fn package(&self, name: &str, needs: &str) -> Project {
        let text = format!("{}\n[registries]\ndefault = \"{}\"\n", manifest(name, "1.2.0", needs), self.address);
        Project::new(&[
            ("rt.toml", &text),
            ("src/mod.ts", "export const day = 1;\n"),
            ("README.md", "# Dates\n"),
            (".env", "SECRET=1\n"),
            ("src/.env", "SECRET=1\n"),
            ("notes.txt", "mine\n"),
        ])
    }
}

/// Runs `rt` with a home of the test, and the programs of its folder `programs` before the others.
fn rt(project: &Project, line: &str, token: Option<&str>) -> Ran {
    let token: Vec<_> = token.into_iter().map(|token| ("RT_REGISTRY_TOKEN", token)).collect();
    rt_with(project, line, &token)
}

/// The same with these variables of the environment.
fn rt_with(project: &Project, line: &str, variables: &[(&str, &str)]) -> Ran {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rt"));
    let path = std::env::var("PATH").expect("PATH");
    command.args(line.split(' ')).current_dir(&project.0);
    for name in ["RT_REGISTRY_TOKEN", "ACTIONS_ID_TOKEN_REQUEST_URL", "ACTIONS_ID_TOKEN_REQUEST_TOKEN"] {
        command.env_remove(name);
    }
    command.env("XDG_CACHE_HOME", project.0.join("user-cache")).env("HOME", project.0.join("home"));
    command.env("PATH", format!("{}:{path}", project.0.join("programs").display()));
    command.envs(variables.iter().copied());
    Ran::of(&command.output().expect("rt runs"))
}

#[test]
fn a_workflow_publishes_with_its_identity() {
    let desk = desk(vec![json(200, "{\"value\":\"a.b.c\"}"), json(200, "{\"access_token\":\"secret-3\"}")]);
    let project = desk.package("@acme/dates", "");
    let address = format!("{}/identity?version=1", desk.address);
    let workflow = [("ACTIONS_ID_TOKEN_REQUEST_URL", address.as_str()), ("ACTIONS_ID_TOKEN_REQUEST_TOKEN", "github-1")];
    let ran = rt_with(&project, "publish", &workflow);
    assert_eq!(ran.code, 0, "{}", ran.err);
    let asked = desk.asked();
    assert_eq!(asked.len(), 3);
    let audience = desk.address.replace(':', "%3A").replace('/', "%2F");
    assert_eq!(asked[0].line, format!("GET /identity?version=1&audience={audience} HTTP/1.1"));
    assert_eq!(asked[0].field("authorization"), Some("Bearer github-1"));
    assert_eq!((asked[1].line.as_str(), asked[1].field("authorization")), ("POST /api/v1/oidc/token HTTP/1.1", None));
    let form = "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Atoken-exchange&subject_token=a.b.c&\
                subject_token_type=urn%3Aietf%3Aparams%3Aoauth%3Atoken-type%3Ajwt&resource=%40acme%2Fdates";
    assert_eq!(String::from_utf8_lossy(&asked[1].body), form);
    assert_eq!(asked[2].field("authorization"), Some("Bearer secret-3"));

    // A token that somebody gives is the one that is used.
    let both = [workflow[0], workflow[1], ("RT_REGISTRY_TOKEN", "secret-1")];
    assert_eq!(rt_with(&project, "publish", &both).code, 0);
    let asked = desk.asked();
    assert_eq!((asked.len(), asked[3].field("authorization")), (4, Some("Bearer secret-1")));
}

#[test]
fn a_workflow_that_may_not_publish_hears_why() {
    let why = "{\"error\":\"invalid_target\",\"error_description\":\"`release.yml` does not publish `@acme/dates`\"}";
    let desk = desk(vec![json(200, "{\"value\":\"a.b.c\"}"), json(400, why), json(403, "{}")]);
    let project = desk.package("@acme/dates", "");
    let workflow =
        [("ACTIONS_ID_TOKEN_REQUEST_URL", desk.address.as_str()), ("ACTIONS_ID_TOKEN_REQUEST_TOKEN", "github-1")];
    let run = || rt_with(&project, "publish", &workflow);
    assert_eq!(run(), Ran::new(1, "", "error: `release.yml` does not publish `@acme/dates`\n"));
    let message = "error: GitHub does not say which workflow this is: it answers with the status 403\n";
    assert_eq!(run(), Ran::new(1, "", message));
    let open = [("ACTIONS_ID_TOKEN_REQUEST_URL", "http://github.example/x"), workflow[1]];
    let ran = rt_with(&project, "publish", &open);
    assert!(ran.code == 1 && ran.err.contains("does not start with https://"), "{}", ran.err);
}

#[test]
fn an_archive_is_checked_and_opened() {
    let desk = desk(Vec::new());
    let project = desk.package("@acme/dates", "");
    assert_eq!(rt(&project, "publish --dry-run", None).code, 0);
    let ran = rt(&project, "unpack .rt/publish/dates-1.2.0.tar.zst --out copy", None);
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(ran.out.starts_with("{\"name\":\"@acme/dates\",\"version\":\"1.2.0\","), "{}", ran.out);
    assert_eq!(fs::read(project.0.join("copy/src/mod.ts")).expect("the file"), b"export const day = 1;\n");
    let ran = rt(&project, "unpack .rt/publish/dates-1.2.0.tar.zst --out copy", None);
    assert!(ran.code == 1 && ran.err.starts_with("error: `copy` exists"), "{}", ran.err);
    let ran = rt(&project, "unpack rt.toml", None);
    assert!(ran.code == 1 && ran.err.starts_with("error: the package has a wrong archive: "), "{}", ran.err);
    assert_eq!(rt(&project, "unpack nothing", None).code, 3);
    assert_eq!(rt(&project, "unpack", None).code, 2);
}

/// A `secret-tool` that does what this script says.
fn program(project: &Project, script: &str) {
    project.write("programs/secret-tool", format!("#!/bin/sh\n{script}\n").as_bytes());
    let path = project.0.join("programs/secret-tool");
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("a program");
}

fn without_keyring(project: &Project) {
    program(project, "exit 1");
}

#[test]
fn a_package_is_published_with_its_files_and_nothing_else() {
    let desk = desk(Vec::new());
    let project = desk.package("@acme/dates", "");
    let ran = rt(&project, "publish", Some("secret-1"));
    let said = format!("published `@acme/dates` 1.2.0 in `{}`, which builds it now for each target\n", desk.address);
    assert_eq!(ran, Ran::new(0, "", &said));
    let asked = desk.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].line, "PUT /api/v1/packages/acme/dates/1.2.0 HTTP/1.1");
    assert_eq!(asked[0].field("authorization"), Some("Bearer secret-1"));
    let files = unpack(&asked[0].body).expect("an archive");
    assert_eq!(files.keys().collect::<Vec<_>>(), ["README.md", "rt.toml", "src/mod.ts"]);
}

#[test]
fn a_published_package_keeps_what_it_exports_and_what_is_internal() {
    let registry = Registry::new();
    let exports = "\n[package.exports]\n\".\" = \"src/mod.ts\"\n\"./testing\" = \"src/testing.ts\"\n";
    let text = manifest("@acme/dates", "1.2.0", "") + &registry.table() + exports;
    let days = "/** @internal */\nexport const secret = 1;\n\n/** The first day. */\nexport const day = 1;\n\n\
                /** What no entry point exports. */\nexport const hidden = 2;\n";
    let project = Project::new(&[
        ("rt.toml", &text),
        ("src/mod.ts", "export { day, secret } from \"./days\";\n"),
        ("src/testing.ts", "/** A day for tests. */\nexport const sample = 1;\n"),
        ("src/days.ts", days),
    ]);
    assert_eq!(rt(&project, "publish --dry-run", None).code, 0);
    let archive = ".rt/publish/dates-1.2.0.tar.zst";
    let files = unpack(&fs::read(project.0.join(archive)).expect("the archive")).expect("an archive");
    registry.put("@acme/dates", "1.2.0", "", "", &files);

    let shop = manifest("shop", "1.0.0", "\"@acme/dates\" = \"1\"") + &registry.table();
    project.write("shop/rt.toml", shop.as_bytes());
    let check = |main: &str| {
        project.write("shop/src/main.ts", main.as_bytes());
        let ran = project.rt_in("shop", "check");
        (ran.code, ran.err.lines().next().unwrap_or_default().to_owned())
    };
    let message = "error[module::not-exported]: `@acme/dates/src/days` is not an export of `@acme/dates`, which exports \
                   `.`, `./testing`";
    let found = check("import { hidden } from \"@acme/dates/src/days\";\nconsole.log(hidden);\n");
    assert_eq!(found, (1, message.to_owned()));
    let message = "error[module::internal]: `secret` is marked `@internal`: only `@acme/dates` uses it";
    let found = check("import { secret } from \"@acme/dates\";\nconsole.log(secret);\n");
    assert_eq!(found, (1, message.to_owned()));
    let right = "import { day } from \"@acme/dates\";\nimport { sample } from \"@acme/dates/testing\";\n\
                 console.log(day, sample);\n";
    assert_eq!(check(right).0, 0);

    // The registry makes the documentation from the archive.
    assert_eq!(rt(&project, &format!("unpack {archive} --out copy"), None).code, 0);
    let told = project.rt_in("copy", "doc --json").out;
    for name in ["@acme/dates", "@acme/dates/testing", "day", "sample"] {
        assert!(told.contains(&format!("\"name\":\"{name}\"")), "{name} is not in {told}");
    }
    assert!(!told.contains("secret") && !told.contains("hidden"), "{told}");
}

#[test]
fn a_dry_run_leaves_the_archive_and_sends_nothing() {
    let desk = desk(Vec::new());
    let project = desk.package("@acme/dates", "");
    let ran = rt(&project, "publish --dry-run", None);
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(ran.out.contains("       22  src/mod.ts\n"), "{}", ran.out);
    let archive = fs::read(project.0.join(".rt/publish/dates-1.2.0.tar.zst")).expect("the archive");
    assert_eq!(unpack(&archive).expect("an archive").len(), 3);
    assert!(desk.asked().is_empty());
    assert_eq!(fs::read_dir(project.0.join("user-cache/rt/publish")).expect("the cache").count(), 0);
}

#[test]
fn a_package_with_errors_or_without_a_file_is_not_sent() {
    let desk = desk(Vec::new());
    let project = desk.package("@acme/dates", "");
    project.write("src/mod.ts", b"export const day: number = \"\";\n");
    let ran = rt(&project, "publish", Some("secret-1"));
    assert!(ran.code == 1 && ran.err.starts_with("error[type::not-assignable]: "), "{}", ran.err);
    // The project has the module and its archive does not.
    project.write("src/mod.ts", b"export { day } from \"../other/day\";\n");
    project.write("other/day.ts", b"export const day = 1;\n");
    assert_eq!(rt(&project, "check", None).code, 0);
    let ran = rt(&project, "publish", Some("secret-1"));
    assert!(ran.code == 1 && ran.err.starts_with("error[module::not-found]: "), "{}", ran.err);
    assert!(desk.asked().is_empty());
}

#[test]
fn what_others_cannot_have_is_refused() {
    let desk = desk(Vec::new());
    let first = |project: &Project| {
        let ran = rt(project, "publish", Some("secret-1"));
        (ran.code, ran.err)
    };
    let message = "error: `dates` has no scope, and a registry takes names such as `@scope/dates`\n";
    assert_eq!(first(&desk.package("dates", "")), (1, message.to_owned()));
    let project = desk.package("@acme/dates", "zones = { path = \"zones\" }");
    project.write("zones/rt.toml", manifest("zones", "0.1.0", "").as_bytes());
    project.write("zones/src/mod.ts", b"export {};\n");
    let message = "error: `zones` comes from a folder of this machine, and who installs the package cannot have it: give \
                   it a `version` too\n";
    assert_eq!(first(&project), (1, message.to_owned()));
    assert!(desk.asked().is_empty());
}

#[test]
fn the_reason_of_the_registry_is_told() {
    let taken = json(409, "{\"title\":\"Conflict\",\"detail\":\"`@acme/dates` 1.2.0 \\u001b[31mexists\"}");
    let desk = desk(vec![taken, json(401, "{}"), json(500, "")]);
    let project = desk.package("@acme/dates", "");
    without_keyring(&project);
    let run = || rt(&project, "publish", Some("secret-1"));
    assert_eq!(run(), Ran::new(1, "", "error: `@acme/dates` 1.2.0 [31mexists\n"));
    let message = format!("error: `{}` does not know this account: run `rt login`\n", desk.address);
    assert_eq!(run(), Ran::new(1, "", &message));
    let ran = run();
    assert!(ran.code == 3 && ran.err.starts_with("error[dep::source]: "), "{}", ran.err);
    let ran = rt(&project, "publish", None);
    assert!(ran.code == 1 && ran.err.starts_with("error: there is no account for "), "{}", ran.err);
}

#[test]
fn a_version_is_withdrawn_and_brought_back() {
    let desk = desk(vec![(204, Vec::new(), Vec::new()), (204, Vec::new(), Vec::new())]);
    let project = desk.package("@acme/dates", "");
    let ran = rt(&project, "yank @acme/dates@1.2.0", Some("secret-1"));
    let said = "`@acme/dates` 1.2.0 is not chosen any more; who has it locked keeps it\n";
    assert_eq!(ran, Ran::new(0, "", said));
    let ran = rt(&project, "yank @acme/dates@1.2.0 --undo", Some("secret-1"));
    assert_eq!(ran, Ran::new(0, "", "`@acme/dates` 1.2.0 can be chosen again\n"));
    let sent: Vec<_> = desk.asked().into_iter().map(|asked| (asked.line, asked.body)).collect();
    let line = "PUT /api/v1/packages/acme/dates/1.2.0/yanked HTTP/1.1".to_owned();
    assert_eq!(sent, [(line.clone(), b"{\"yanked\":true}".to_vec()), (line, b"{\"yanked\":false}".to_vec())]);
    assert_eq!(rt(&project, "yank @acme/dates", Some("secret-1")).code, 2);
}

/// The answers of a login that the person ends after a while.
fn login() -> Vec<Answer> {
    let start = "{\"device_code\":\"d/1\",\"user_code\":\"ABCD-EFGH\",\"verification_uri\":\"https://r.example/device\",\
                 \"expires_in\":600,\"interval\":0}";
    vec![
        json(200, start),
        json(400, "{\"error\":\"authorization_pending\"}"),
        json(200, "{\"access_token\":\"secret-2\",\"token_type\":\"bearer\"}"),
    ]
}

#[test]
fn a_login_leaves_the_token_in_a_file_of_the_user() {
    let desk = desk(login().into_iter().chain([(204, Vec::new(), Vec::new())]).collect());
    let project = desk.package("@acme/dates", "");
    without_keyring(&project);
    let ran = rt(&project, "login", None);
    assert!(ran.err.starts_with("open https://r.example/device and write the code ABCD-EFGH\n"), "{}", ran.err);
    assert!(ran.code == 0 && !ran.err.contains("secret-2") && ran.out.is_empty(), "{}", ran.err);
    let form = "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code&device_code=d%2F1&client_id=rt";
    assert_eq!(String::from_utf8_lossy(&desk.asked()[1].body), form);
    let path = project.0.join("home/.rt/credentials.toml");
    assert_eq!(fs::metadata(&path).expect("the file").permissions().mode() & 0o777, 0o600);
    let text = format!("[tokens]\n\"{}\" = \"secret-2\"\n", desk.address);
    assert_eq!(fs::read_to_string(&path).expect("the file"), text);

    let ran = rt(&project, "logout", None);
    assert_eq!(ran, Ran::new(0, "", &format!("logged out of `{}`\n", desk.address)));
    let last = desk.asked().pop().expect("a request");
    assert_eq!(last.line, "DELETE /api/v1/tokens/current HTTP/1.1");
    assert_eq!(last.field("authorization"), Some("Bearer secret-2"));
    assert!(!fs::read_to_string(&path).expect("the file").contains("secret-2"));
    let ran = rt(&project, "logout", None);
    assert_eq!(ran, Ran::new(0, "", &format!("there is no account for `{}`\n", desk.address)));
}

#[test]
fn the_keyring_of_the_system_is_used_when_it_answers() {
    let desk = desk(login());
    let project = desk.package("@acme/dates", "");
    let script = "f=\"$HOME/keyring\"\ncase \"$1\" in\nstore) mkdir -p \"$HOME\"; cat > \"$f\";;\n\
                  lookup) cat \"$f\";;\nclear) rm \"$f\";;\nesac";
    program(&project, script);
    let ran = rt(&project, "login", None);
    assert!(ran.code == 0 && ran.err.ends_with("the token is in the keyring of the system\n"), "{}", ran.err);
    assert!(!project.0.join("home/.rt/credentials.toml").exists());
    assert_eq!(rt(&project, "publish", None).code, 0);
    let last = desk.asked().pop().expect("a request");
    assert_eq!(last.field("authorization"), Some("Bearer secret-2"));
}

#[test]
fn a_token_does_not_leave_the_machine_without_tls() {
    let text = manifest("@acme/dates", "1.2.0", "") + "\n[registries]\ndefault = \"http://registry.example\"\n";
    let project = Project::new(&[("rt.toml", &text), ("src/mod.ts", "export {};\n")]);
    let ran = rt(&project, "publish", Some("secret-1"));
    assert!(ran.code == 3 && ran.err.contains("starts with https://"), "{}", ran.err);
    let ran = rt(&project, "login --registry ours", None);
    assert!(ran.code == 2 && ran.err.starts_with("error: `[registries]` has no `ours`"), "{}", ran.err);
}
