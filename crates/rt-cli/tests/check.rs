//! `rt check` over projects on disk: what it finds, where it prints it and its exit code (040 FR-001 to FR-004,
//! FR-006).

mod support;

use std::fs;
use std::path::Path;

use support::{MANIFEST, Project, Ran};

/// What `rt check` prints of each diagnostic.
trait Found {
    /// The first line of each diagnostic and the line of its place.
    fn found(&self) -> Vec<(&str, &str)>;
}

impl Found for Ran {
    fn found(&self) -> Vec<(&str, &str)> {
        let lines: Vec<&str> = self.err.lines().collect();
        let places = lines.windows(2).filter(|pair| pair[1].trim_start().starts_with("--> "));
        places.map(|pair| (pair[0], pair[1].trim_start().trim_start_matches("--> "))).collect()
    }
}

#[test]
fn a_right_project_ends_in_success() {
    let project = Project::app(&[
        ("src/main.ts", "import { twice } from \"./lib/twice\";\nconst n: number = twice(2);\nexport { n };\n"),
        ("src/lib/twice.ts", "export function twice(n: number): number {\n  return n * 2;\n}\n"),
    ]);
    assert_eq!(project.rt("check"), Ran::new(0, "", "checked 2 modules: no errors\n"));
    assert_eq!(project.rt("check --quiet"), Ran::new(0, "", ""));
    assert_eq!(project.rt_in("src/lib", "check").code, 0, "the manifest is found in a folder above");
    assert_eq!(project.rt_in("..", &format!("-C {} check", project.0.display())).code, 0);
    assert_eq!(project.rt_in("src", "check --manifest-path ../rt.toml --jobs 1").code, 0);
    assert_eq!(project.rt("check --format json"), Ran::new(0, "", "checked 2 modules: no errors\n"));
}

#[test]
fn a_type_error_is_printed_at_its_place() {
    let project = Project::app(&[("src/main.ts", "const n: number = \"two\";\nexport { n };\n")]);
    let ran = project.rt("check");
    assert_eq!((ran.code, ran.out.as_str()), (1, ""));
    let start = "\
error[type::not-assignable]: Type 'string' is not assignable to type 'number'.
 --> src/main.ts:1:7
  |
1 | const n: number = \"two\";
  |       ^
";
    assert!(ran.err.starts_with(start), "{}", ran.err);
    assert!(ran.err.ends_with("\n1 error\n"), "{}", ran.err);
    assert!(!ran.err.contains('\u{1b}'), "no colours outside a terminal");
    assert!(project.rt("check --color always").err.starts_with("\u{1b}[1;31merror"));
}

#[test]
fn only_the_main_module_and_the_tests_wait_at_their_top() {
    let wait = "await Promise.resolve();\nexport {};\n";
    let project = Project::app(&[
        ("src/main.ts", "import \"./lib/main\";\nimport \"../main\";\nawait Promise.resolve();\n"),
        ("src/lib/main.ts", wait),
        ("main.ts", wait),
        ("tests/a.test.ts", wait),
    ]);
    let ran = project.rt("check");
    let places: Vec<&str> = ran.found().iter().map(|(_, place)| *place).collect();
    assert_eq!(places, ["src/lib/main.ts:1:1", "main.ts:1:1"], "{}", ran.err);
    assert_eq!(project.rt("check tests").code, 0);
}

#[test]
fn the_declarations_of_the_environment_have_no_error() {
    let file = rtc_types::File { name: "rt-env.d.ts", text: rt_project::templates::RT_ENV };
    assert_eq!(rtc_types::check(&[file]).diagnostics, []);
}

#[test]
fn a_new_project_knows_the_numeric_types_and_the_context() {
    let folder = Project::new(&[("README.md", "")]);
    assert_eq!(folder.rt("new demo --no-git").code, 0);
    let main = "export const total: i64 = 1;\nexport const byte: u8 = 2;\n\
        export function same(ctx: Ctx): Ctx {\n  return ctx;\n}\n";
    folder.write("demo/src/main.ts", main.as_bytes());
    let ran = folder.rt("-C demo check src");
    assert_eq!((ran.code, ran.err.as_str()), (0, "checked 1 module: no errors\n"));
}

#[test]
fn every_module_knows_the_declarations_of_the_environment() {
    let project = Project::app(&[
        (
            "src/main.ts",
            "import { path } from \"./path\";\nconst port: i64 = 80;\nconst wrong: u8 = \"1\";\nconst mode: string = rt.mode;\nexport { mode, path, port, wrong };\nexport const size: i32 = comptime(() => 1);\n",
        ),
        ("src/path.ts", "export function path(ctx: Ctx<{ id: i64 }>): Ctx<{ id: i64 }> {\n  return ctx;\n}\n"),
    ]);
    let ran = project.rt("check");
    assert_eq!(ran.found().iter().map(|(_, place)| *place).collect::<Vec<_>>(), ["src/main.ts:3:7"], "{}", ran.err);
}

#[test]
fn an_import_that_leads_nowhere_is_reported_once() {
    let project = Project::app(&[(
        "src/main.ts",
        "import { a } from \"./missing\";\nimport type { B } from \"rt:nothing\";\nexport const c = a;\nexport type D = B;\nexport type E = import(\"./gone\").E;\n",
    )]);
    let ran = project.rt("check");
    let places: Vec<(&str, &str)> = ran.found();
    let codes: Vec<(&str, &str)> =
        places.iter().map(|(message, place)| (message.split(']').next().expect("a code"), *place)).collect();
    let expected = [
        ("error[module::not-found", "src/main.ts:1:19"),
        ("error[module::unknown-std", "src/main.ts:2:24"),
        ("error[module::not-found", "src/main.ts:5:24"),
    ];
    assert_eq!(codes, expected, "{}", ran.err);
}

#[test]
fn the_syntax_the_types_and_the_strict_rules_are_reported_by_file() {
    let project = Project::app(&[
        ("src/main.ts", "import \"./a\";\nimport \"./b\";\nconst x: any = 1;\nexport { x };\n"),
        ("src/a.ts", "export const a = ;\n"),
        ("src/b.ts", "export const b: string = 1;\n"),
        ("src/unused.ts", "export const c: string = 1;\n"),
    ]);
    let ran = project.rt("check");
    let places: Vec<&str> = ran.found().iter().map(|(_, place)| *place).collect();
    assert_eq!(places, ["src/main.ts:3:10", "src/a.ts:1:18", "src/b.ts:1:14"], "{}", ran.err);
    assert!(ran.err.ends_with("\n3 errors\n"), "{}", ran.err);
}

#[test]
fn the_formats_for_programs_go_to_standard_output() {
    let project = Project::app(&[("src/main.ts", "const n: number = \"two\";\nexport { n };\n")]);
    let json = project.rt("check --format json");
    assert_eq!((json.code, json.err.as_str(), json.out.lines().count()), (1, "", 1));
    assert!(json.out.starts_with("{\"code\":\"type::not-assignable\",\"severity\":\"error\","), "{}", json.out);
    let sarif = project.rt("check --format sarif");
    assert_eq!((sarif.code, sarif.err.as_str()), (1, ""));
    assert!(sarif.out.contains("\"ruleId\":\"type::not-assignable\""), "{}", sarif.out);
}

#[test]
fn the_paths_choose_what_is_checked() {
    let project = Project::app(&[
        ("src/main.ts", "export const m: string = 1;\n"),
        ("src/unused.ts", "import { a } from \"./lib/a\";\nexport const u: string = a;\n"),
        ("src/lib/a.ts", "export const a: number = \"1\";\n"),
    ]);
    let places =
        |line: &str| -> Vec<String> { project.rt(line).found().iter().map(|(_, place)| (*place).to_owned()).collect() };
    assert_eq!(places("check"), ["src/main.ts:1:14"]);
    assert_eq!(places("check src/unused.ts"), ["src/unused.ts:2:14"], "what it imports is read and not reported");
    assert_eq!(places("check src/lib src/unused.ts src/lib/a.ts"), ["src/lib/a.ts:1:14", "src/unused.ts:2:14"]);
    assert_eq!(places("-C src check unused.ts"), ["src/unused.ts:2:14"], "a path is relative to the folder of -C");
    project.write("src/unused.ts", b"import { a } from \"./lib/a\";\nexport const u: number = a;\n");
    let told = "checked 1 module: no errors\n";
    assert_eq!(project.rt("check src/unused.ts"), Ran::new(0, "", told), "the one that has an error is not counted");
    let missing = |line: &str| {
        let ran = project.rt(line);
        assert_eq!((ran.code, ran.out.as_str()), (78, ""));
        ran.err
    };
    assert!(missing("check src/none.ts").starts_with("error: cannot check `src/none.ts`: "));
    assert_eq!(missing("check rt.toml"), "error: cannot check `rt.toml`: it has no TypeScript file\n");
    assert_eq!(missing("check /"), "error: cannot check `/`: it is outside the project\n");
}

#[test]
fn a_wrong_manifest_is_a_configuration_error() {
    let project =
        Project::new(&[("rt.toml", "[package]\nname = \"app\"\nversion = \"1.0.0\"\n\n[server]\nprot = 8080\n")]);
    let ran = project.rt("check");
    assert_eq!(ran.found(), [("error[project::manifest]: `[server]` has no key `prot`", "rt.toml:6:1")]);
    assert!(ran.err.contains("did you mean \"port\"?"), "{}", ran.err);
    assert_eq!(ran.code, 78);
    let json = project.rt("check --format json");
    assert!(json.code == 78 && json.out.starts_with("{\"code\":\"project::manifest\""), "{json:?}");
}

#[test]
fn without_a_manifest_there_is_no_project() {
    let project = Project::new(&[("src/main.ts", "")]);
    let folder = project.0.canonicalize().expect("the folder");
    let none = format!("error: there is no `rt.toml` in `{}` or in the folders above it\n", folder.display());
    assert_eq!(project.rt("check"), Ran::new(78, "", &none));
    let missing = project.rt("check --manifest-path other/rt.toml");
    assert!(missing.code == 78 && missing.err.starts_with("error: cannot read `./other/rt.toml`: "), "{missing:?}");
    let folder = project.rt("-C none check");
    assert!(folder.code == 78 && folder.err.starts_with("error: cannot open the folder `none`: "), "{folder:?}");
}

#[test]
fn a_dependency_of_a_path_gives_what_it_exports() {
    let manifest = |rest: &str| format!("{MANIFEST}\n{rest}");
    let files = [
        (
            "app/src/main.ts",
            "import { one } from \"other\";\nimport { two } from \"other/two\";\nexport const n: string = one + two;\n",
        ),
        ("other/src/mod.ts", "export const one: number = 1;\n"),
        ("other/src/two.ts", "export const two: number = 2;\n"),
    ];
    let project = Project::new(&files);
    project.write("app/rt.toml", manifest("[dependencies]\nother = { path = \"../other\" }\n").as_bytes());
    let exports = "exports = { \".\" = \"src/mod.ts\", \"./two\" = \"src/two.ts\" }\n";
    let other = format!("[package]\nname = \"other\"\nversion = \"1.0.0\"\n{exports}");
    project.write("other/rt.toml", other.as_bytes());
    let ran = project.rt_in("app", "check");
    let message = "error[type::not-assignable]: Type 'number' is not assignable to type 'string'.";
    assert_eq!(ran.found(), [(message, "src/main.ts:3:14")], "{}", ran.err);
    project.write("other/rt.toml", b"[package]\n");
    let wrong = project.rt_in("app", "check");
    assert!(wrong.code == 78 && wrong.err.contains("`[package]` has no `name`"), "{wrong:?}");
    fs::remove_file(project.0.join("other/rt.toml")).expect("the manifest");
    let missing = project.rt_in("app", "check");
    assert!(missing.code == 78 && missing.err.contains("other/rt.toml`: "), "{missing:?}");
}

#[test]
fn the_graph_has_every_module_with_its_imports() {
    let project = Project::app(&[
        (
            "src/main.ts",
            "import { a } from \"./a\";\nimport type { T } from \"./t\";\nimport \"./none\";\nexport const b: T = a;\n",
        ),
        ("src/a.ts", "export const a = 1;\n"),
        ("src/t.ts", "export type T = number;\n"),
    ]);
    let expected = "\
src/a.ts
src/main.ts (entry)
  ./a -> src/a.ts
  ./t -> src/t.ts
  ./none -> not found
src/t.ts (types only)
";
    assert_eq!(project.rt("check --graph").out, expected);
}

#[test]
fn bytes_that_are_not_text_do_not_move_the_places() {
    let project = Project::app(&[]);
    project.write("src/main.ts", b"\xef\xbb\xbf// \xff\xfe\nexport const n: string = 1;\n");
    let ran = project.rt("check");
    assert_eq!(ran.code, 1);
    assert!(ran.found().iter().any(|(message, _)| message.contains("syntax::invalid-utf8")), "{}", ran.err);
    assert!(ran.err.contains("// ??"), "{}", ran.err);
}

#[test]
fn links_are_followed() {
    let project =
        Project::app(&[("src/main.ts", "import \"./linked/a\";\n"), ("lib/a.ts", "export const a: string = 1;\n")]);
    std::os::unix::fs::symlink(Path::new("../lib"), project.0.join("src/linked")).expect("a link");
    let ran = project.rt("check");
    assert_eq!(ran.found().iter().map(|(_, place)| *place).collect::<Vec<_>>(), ["lib/a.ts:1:14"], "{}", ran.err);
}

#[test]
fn an_option_of_tsconfig_that_rt_needs_and_is_changed_is_a_warning() {
    let right = rt_project::templates::TSCONFIG;
    let app = |config: &str| {
        let project = Project::app(&[("src/main.ts", "export {};\n"), ("tsconfig.json", config)]);
        project.rt("check")
    };
    assert_eq!(app(right), Ran::new(0, "", "checked 1 module: no errors\n"));
    let more = right.replace("\"strict\": true,", "\"strict\": true, // checked\n    \"noUnusedLocals\": true,");
    assert_eq!(app(&more).err, "checked 1 module: no errors\n", "comments and other options are fine");
    let drift = |config: &str| {
        let ran = app(config);
        assert_eq!((ran.code, ran.out.as_str()), (0, ""), "{}", ran.err);
        ran.found().iter().map(|(message, place)| format!("{message} {place}")).collect::<Vec<_>>()
    };
    let warning = "warning[project::tsconfig-drift]: ";
    assert_eq!(
        drift(&right.replace("\"strict\": true", "\"strict\": false")),
        [format!("{warning}`compilerOptions.strict` is `false`, and rt compiles with `true` tsconfig.json:3:15")]
    );
    assert_eq!(
        drift(&right.replace("    \"noImplicitOverride\": true,\n", "")),
        [format!(
            "{warning}`compilerOptions` has no `noImplicitOverride`, and rt compiles with `true` tsconfig.json:2:3"
        )]
    );
    assert_eq!(
        drift(&right.replace("\"types\"", "\"experimentalDecorators\": true,\n    \"types\"")),
        [format!(
            "{warning}`compilerOptions.experimentalDecorators` is `true`, and rt compiles with `false` tsconfig.json:22:31"
        )]
    );
    assert_eq!(
        drift("{ \"include\": ["),
        [format!("{warning}`tsconfig.json` cannot be read as JSON tsconfig.json:1:1")]
    );
    assert_eq!(drift("[]").len(), 1);
    assert_eq!(drift(&right.replace("\"ES2024\",\n", "\"es2024\",\n")), Vec::<String>::new(), "names in any case");
}

#[test]
fn an_option_that_tsconfig_inherits_counts() {
    let base = rt_project::templates::TSCONFIG;
    let own = "{ \"extends\": \"./base.json\", \"include\": [\"rt-env.d.ts\", \"src\", \"tests\"] }";
    let project = Project::app(&[("src/main.ts", "export {};\n"), ("tsconfig.json", own), ("base.json", base)]);
    assert_eq!(project.rt("check").err, "checked 1 module: no errors\n");
    project.write("base.json", base.replace("\"strict\": true", "\"strict\": false").as_bytes());
    let ran = project.rt("check");
    assert_eq!(ran.found().iter().map(|(_, place)| *place).collect::<Vec<_>>(), ["tsconfig.json:1:14"], "{}", ran.err);
    project.write("base.json", own.as_bytes());
    assert_eq!(project.rt("check").code, 0, "a file that extends itself ends");
}

#[test]
fn the_declarations_of_an_older_toolchain_are_written_again() {
    let project = Project::app(&[("src/main.ts", "export {};\n"), ("rt-env.d.ts", "type i32 = number;\n")]);
    let read = |project: &Project| fs::read_to_string(project.0.join("rt-env.d.ts"));
    project.rt("check");
    assert_eq!(read(&project).expect("the file"), rt_project::templates::RT_ENV);
    fs::remove_file(project.0.join("rt-env.d.ts")).expect("removed");
    project.rt("check");
    assert!(read(&project).is_err(), "a project without the file keeps being without it");
}
