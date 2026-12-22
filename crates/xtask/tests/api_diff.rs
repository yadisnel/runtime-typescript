//! `cargo xtask api-diff` over small standard libraries (040 FR-016): what each change asks of the version.

use std::path::Path;
use std::process::Command;

use xtask::api_diff::{Change, Kind, Version, check, compare, findings, library};
use xtask::temp::TempDir;

const OLD: &str = r#"import { limit } from "./limits";
import { now } from "rt:time";
export { limit };
/** The start.
 * @deprecated use `now` */
export const start: number = now();
export interface Options { host: string; readonly port?: number; }
export class Server {
  private count: number = 0;
  readonly options: Options;
  constructor(options: Options) { this.options = options; }
  stop(): void { this.count = 0; }
}
export type Mode = "fast" | "small";
export function serve(options: Options): Server { return new Server(options); }
export function first<T>(all: T[]): T | undefined { return all[0]; }
"#;

fn std(module: &str) -> TempDir {
    let folder = TempDir::new("api-diff-test").expect("a folder");
    write(&folder, "net/mod.ts", module);
    write(&folder, "net/limits.ts", "/** @deprecated */\nexport const limit: number = 3;\n");
    write(&folder, "time/mod.ts", "export function now(): number { return 1; }\n");
    write(&folder, "rtx/new/mod.ts", "this is not read");
    write(&folder, "net/mod.test.ts", "nor is this");
    folder
}

fn write(folder: &Path, path: &str, text: &str) {
    let path = folder.join(path);
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("made");
    std::fs::write(path, text).expect("written");
}

/// What changes when `from` becomes `to` in the module.
fn changes(from: &str, to: &str) -> Vec<Change> {
    assert!(OLD.contains(from), "{from}");
    let (old, new) = (std(OLD), std(&OLD.replacen(from, to, 1)));
    compare(&library(&old).expect("checks"), &library(&new).expect("checks"))
}

fn asks(kind: Kind, text: &str) -> Vec<Change> {
    vec![Change { kind, text: text.to_owned() }]
}

#[test]
fn a_change_that_no_program_sees_asks_nothing() {
    assert_eq!(changes("return all[0]", "const one = all[0]; return one"), []);
    assert_eq!(changes("private count: number = 0;", "private count: number = 0; private more: number = 1;"), []);
}

#[test]
fn more_to_use_is_an_addition() {
    let new = changes("export type Mode", "export const more: number = 1;\nexport type Mode");
    assert_eq!(new, asks(Kind::Addition, "`rt:net` exports `more`, which is new"));
    let optional = changes("port?: number;", "port?: number; name?: string;");
    assert_eq!(optional, asks(Kind::Addition, "the member `name` of `Options` in `rt:net` changed"));
    let method = changes("stop(): void", "port(): number { return 1; }\n  stop(): void");
    assert_eq!(method, asks(Kind::Addition, "the member `port` of `Server` in `rt:net` changed"));
    let parameter = changes("serve(options: Options)", "serve(options: Options, name?: string)");
    assert_eq!(parameter, asks(Kind::Addition, "the type of `serve` of `rt:net` changed"));
    let writable = changes("readonly port", "port");
    assert_eq!(writable, asks(Kind::Addition, "the member `port` of `Options` in `rt:net` changed"));
}

#[test]
fn what_may_stop_a_program_is_a_break() {
    let gone = changes("export type Mode = \"fast\" | \"small\";", "");
    assert_eq!(gone, asks(Kind::Break, "`rt:net` no longer exports `Mode`"));
    let member = |name: &str| asks(Kind::Break, &format!("the member `{name}` of `Options` in `rt:net` changed"));
    assert_eq!(changes("port?: number;", "port?: number; name: string;"), member("name"));
    assert_eq!(changes("host: string", "host: number"), member("host"));
    assert_eq!(changes("host: string", "host?: string"), member("host"));
    assert_eq!(changes("host: string", "readonly host: string"), member("host"));
    assert_eq!(changes("readonly port?: number;", ""), member("port"));
    let mode = asks(Kind::Break, "the definition of `Mode` in `rt:net` changed");
    assert_eq!(changes("\"small\"", "\"little\""), mode);
    let serve = asks(Kind::Break, "the type of `serve` of `rt:net` changed");
    assert_eq!(changes("serve(options: Options)", "serve(options: Options, name: string)"), serve);
    let first = asks(Kind::Break, "the type of `first` of `rt:net` changed");
    assert_eq!(changes("first<T>(all", "first<T extends string>(all"), first);
}

#[test]
fn modules_come_and_go() {
    let (old, new) = (std(OLD), std(OLD));
    write(&new, "files/mod.ts", "export const one: number = 1;\n");
    let (old, new) = (library(&old).expect("checks"), library(&new).expect("checks"));
    assert_eq!(new.keys().collect::<Vec<_>>(), ["files", "net", "net/limits", "time"]);
    assert_eq!(compare(&old, &new), asks(Kind::Addition, "`rt:files` is new"));
    assert_eq!(compare(&new, &old), asks(Kind::Break, "`rt:files` no longer exports `one`"));
}

#[test]
fn a_version_covers_its_changes() {
    let versions = |text: &str| Version::parse(text).expect("a version");
    let found = |new: &str, before: &str, next: &str| {
        let (old, new) = (library(&std(OLD)).expect("checks"), library(&std(new)).expect("checks"));
        findings(&old, &new, versions(before), versions(next))
    };
    let more = format!("{OLD}export const more: number = 1;\n");
    let text = |needed: &str| vec![format!("`rt:net` exports `more`, which is new since {needed}")];
    assert_eq!(found(&more, "1.2.3", "1.2.4"), text("1.2.3: it asks for version 1.3.0"));
    assert_eq!(found(&more, "1.2.3", "1.3.0"), Vec::<String>::new());
    assert_eq!(found(&more, "0.2.3", "0.2.4"), Vec::<String>::new());
    assert_eq!(found(OLD, "1.2.3", "1.2.3"), Vec::<String>::new());

    let without = OLD.replace("export type Mode = \"fast\" | \"small\";\n", "");
    let gone = "`rt:net` no longer exports `Mode` since";
    let unmarked = "`rt:net` removes `Mode`, which 1.2.3 does not mark `@deprecated`".to_owned();
    let early = format!("{gone} 1.2.3: it asks for version 2.0.0");
    assert_eq!(found(&without, "1.2.3", "1.3.0"), [early, unmarked.clone()]);
    assert_eq!(found(&without, "1.2.3", "2.0.0"), [unmarked]);
    assert_eq!(found(&without, "0.2.3", "0.2.4"), [format!("{gone} 0.2.3: it asks for version 0.3.0")]);
    assert_eq!(found(&without, "0.2.3", "0.3.0"), Vec::<String>::new());
    let marked = OLD.replace("export { limit };\n", "").replace("export const start: number = now();\n", "");
    assert_eq!(found(&marked, "1.2.3", "2.0.0"), Vec::<String>::new());
}

#[test]
fn a_library_that_is_wrong_says_where() {
    let wrong = |text: &str| library(&std(text)).expect_err("wrong");
    assert_eq!(wrong("export const = 1;"), "std/net/mod.ts does not parse");
    assert!(wrong("export const one: number = \"1\";\n").starts_with("std/net/mod.ts does not check: "));
}

#[test]
fn the_last_release_is_the_one_compared() {
    let root = TempDir::new("api-diff-repository").expect("a folder");
    let git = |args: &[&str]| {
        let identity = ["-c", "user.name=rt", "-c", "user.email=rt@example.com", "-c", "commit.gpgsign=false"];
        let output = Command::new("git").arg("-C").arg(&*root).args(identity).args(args).output().expect("git runs");
        assert!(output.status.success(), "{args:?}: {}", String::from_utf8_lossy(&output.stderr));
    };
    let release = |version: &str, text: &str| {
        write(&root, "Cargo.toml", &format!("[workspace.package]\nversion = \"{version}\"\n"));
        write(&root, "std/one/mod.ts", text);
    };
    git(&["init", "-q"]);
    release("1.9.0", "export const one: number = 1;\n");
    assert_eq!(check(&root, None), Ok(Vec::new()), "no release");
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "one"]);
    git(&["tag", "v1.9.0"]);
    let both = "export const one: number = 1;\nexport const two: number = 2;\n";
    release("1.10.0", both);
    assert_eq!(check(&root, None), Ok(Vec::new()));
    git(&["commit", "-qam", "two"]);
    git(&["tag", "v1.10.0"]);
    release("1.10.1", &format!("{both}export const three: number = 3;\n"));
    let three = "`rt:one` exports `three`, which is new since 1.10.0: it asks for version 1.11.0";
    assert_eq!(check(&root, None), Ok(vec![three.to_owned()]));
    assert_eq!(check(&root, Some("v1.9.0")).map(|found| found.len()), Ok(0), "1.10.1 follows 1.9.0 with additions");
    assert!(check(&root, Some("next")).is_err());
    assert!(check(&root, Some("v3.0.0")).is_err());
    write(&root, "Cargo.toml", "");
    assert_eq!(check(&root, None), Err("Cargo.toml has no version".to_owned()));
}
