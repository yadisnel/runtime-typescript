//! Workspaces and the boundaries of their packages over folders on disk: each diagnostic with a
//! workspace that has it and the same one corrected.

use crate::support::{Project, Ran};

const ROOT: &str = "[workspace]\nmembers = [\"modules/*\", \"apps/*\"]\n";
const LAYERS: &str = "\n[boundaries]\nlayers = [\n  { name = \"domain\", path = \"src/domain/**\" },\n  \
    { name = \"infra\", path = \"src/infra/**\" },\n]\nrules = [\n  \
    { from = \"domain\", allow = [\"domain\", \"rt:num\"] },\n]\n";

fn package(name: &str, needs: &[&str]) -> String {
    let first = format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n\n[dependencies]");
    let needs = needs.iter().map(|need| format!("\"{need}\" = {{ workspace = true }}"));
    [first].into_iter().chain(needs).collect::<Vec<_>>().join("\n") + "\n"
}

/// A shop with a catalogue whose domain is apart, without anything against its rules.
fn shop() -> Project {
    let catalog = package("@shop/catalog", &[])
        + "\n[package.exports]\n\".\" = \"src/mod.ts\"\n\"./testing\" = \"src/testing.ts\"\n"
        + LAYERS;
    Project::new(&[
        ("rt.toml", ROOT),
        ("apps/shop/rt.toml", &package("@shop/shop", &["@shop/catalog"])),
        ("apps/shop/src/main.ts", "import { product } from \"@shop/catalog\";\nconsole.log(product.name);\n"),
        ("modules/catalog/rt.toml", &catalog),
        ("modules/catalog/src/mod.ts", "export { product } from \"./domain/product\";\nimport \"./infra/db\";\n"),
        ("modules/catalog/src/testing.ts", "export const sample = 1;\n"),
        ("modules/catalog/src/domain/product.ts", "export const product = { name: \"tea\" };\n"),
        ("modules/catalog/src/infra/db.ts", "export const table = \"products\";\n"),
    ])
}

/// What `rt check` prints of the first problem: its line, the place and the notes.
fn told(ran: &Ran) -> Vec<&str> {
    let lines = ran.err.lines().map(str::trim_start);
    lines.filter(|line| ["error[", "--> ", "= note"].iter().any(|start| line.starts_with(start))).collect()
}

/// `rt check` and `rt check --boundaries` say the same at the root of the workspace, and `rt build` of the shop fails too.
fn refused(project: &Project) -> Vec<String> {
    let whole = project.rt("check");
    assert_eq!(whole.code, 1, "{}", whole.err);
    let quick = project.rt("check --boundaries");
    assert_eq!(told(&whole), told(&quick), "{}", quick.err);
    assert_eq!(project.rt("build -p @shop/shop").code, 1);
    told(&whole).into_iter().map(str::to_owned).collect()
}

fn accepted(project: &Project) {
    assert_eq!(project.rt("check").code, 0, "{}", project.rt("check").err);
    assert_eq!(project.rt("check --boundaries").code, 0);
}

#[test]
fn a_right_workspace_checks_from_its_root_and_from_a_member() {
    let project = shop();
    assert_eq!(project.rt("check"), Ran::new(0, "", "checked 8 modules: no errors\n"));
    assert_eq!(project.rt_in("apps/shop", "check"), Ran::new(0, "", "checked 4 modules: no errors\n"));
    let by_name = project.rt("check -p @shop/catalog");
    assert_eq!(by_name, Ran::new(0, "", "checked 4 modules: no errors\n"));
    assert_eq!(project.rt("check -p modules/catalog"), by_name);
    assert_eq!(project.rt("check modules/catalog/src/testing.ts"), Ran::new(0, "", "checked 1 module: no errors\n"));
    assert!(project.0.join("rt.lock").is_file() && !project.0.join("apps/shop/rt.lock").exists());
    let ran = project.rt("check -p @shop/catalogue");
    let message = "error: the workspace has no member `@shop/catalogue`; did you mean `@shop/catalog`?\n";
    assert_eq!(ran, Ran::new(78, "", message));
}

#[test]
fn a_member_that_is_no_package_is_an_error_and_a_pattern_may_take_none() {
    let project = shop();
    project.write("rt.toml", b"[workspace]\nmembers = [\"modules/*\", \"apps/shop\", \"tools/*\"]\n");
    accepted(&project);
    project.write("rt.toml", b"[workspace]\nmembers = [\"modules/*\", \"apps/shops\"]\n");
    let ran = project.rt("check");
    assert!(ran.code == 78 && ran.err.contains("`workspace.members` has `apps/shops`, which is no package"), "{ran:?}");
    project.write("rt.toml", format!("{ROOT}default-members = [\"apps/shop\", \"apps/shops\"]\n").as_bytes());
    let ran = project.rt("check");
    let wanted = "`workspace.default-members` has `apps/shops`, which is no package";
    assert!(ran.code == 78 && ran.err.contains(wanted), "{ran:?}");
}

#[test]
fn a_file_that_a_package_does_not_export_is_refused() {
    let project = shop();
    let main = "import { table } from \"@shop/catalog/src/infra/db\";\nconsole.log(table);\n";
    project.write("apps/shop/src/main.ts", main.as_bytes());
    let message = "error[module::not-exported]: `@shop/catalog/src/infra/db` is not an export of `@shop/catalog`, which \
                   exports `.`, `./testing`";
    assert_eq!(refused(&project)[..2], [message, "--> apps/shop/src/main.ts:1:23"]);
    project
        .write("apps/shop/src/main.ts", b"import { sample } from \"@shop/catalog/testing\";\nconsole.log(sample);\n");
    accepted(&project);
}

#[test]
fn an_internal_name_is_refused_outside_its_package() {
    let project = shop();
    project.write(
        "modules/catalog/src/domain/product.ts",
        b"/** @internal */\nexport const secret = 1;\nexport const product = { name: \"tea\", secret };\n",
    );
    project.write("modules/catalog/src/mod.ts", b"export * from \"./domain/product\";\n");
    project.write("apps/shop/src/main.ts", b"import { secret } from \"@shop/catalog\";\nconsole.log(secret);\n");
    let message = "error[module::internal]: `secret` is marked `@internal`: only `@shop/catalog` uses it";
    assert_eq!(refused(&project), [message, "--> apps/shop/src/main.ts:1:10"]);
    project.write("apps/shop/src/main.ts", b"import { product } from \"@shop/catalog\";\nconsole.log(product.name);\n");
    accepted(&project);
}

#[test]
fn a_layer_that_imports_against_its_rules_is_refused() {
    let project = shop();
    let path = "modules/catalog/src/domain/product.ts";
    project.write(path, b"import { table } from \"../infra/db\";\nexport const product = { name: table };\n");
    let note = "= note: modules/catalog/rt.toml:17: `domain` may import only `domain`, `rt:num`";
    let message = "error[module::boundary]: `domain` may not import `infra`";
    assert_eq!(refused(&project), [message, "--> modules/catalog/src/domain/product.ts:1:23", note]);
    let ran = project.rt_in("modules/catalog", "check --boundaries --explain src/domain/product.ts");
    let layer = "`src/domain/product.ts` is in the layer `domain`, whose files are `src/domain/**`\n  \
                 modules/catalog/rt.toml:17: `domain` may import only `domain`, `rt:num`\n";
    assert_eq!(ran, Ran::new(0, layer, ""));
    let ran = project.rt("check --boundaries --explain modules/catalog/src/mod.ts");
    assert_eq!(ran, Ran::new(0, "`src/mod.ts` is in no layer\n", ""));
    project.write(path, b"export const product = { name: \"tea\" };\n");
    accepted(&project);
}

#[test]
fn a_package_that_imports_against_the_rules_of_the_workspace_is_refused() {
    let project = shop();
    let rule = "\n[workspace.boundaries]\nrules = [{ from = \"apps/*\", deny = [\"modules/*\"] }]\n";
    project.write("rt.toml", format!("{ROOT}{rule}").as_bytes());
    let message = "error[module::boundary]: `@shop/shop` may not import `@shop/catalog`";
    let note = "= note: rt.toml:5: `apps/*` may not import `modules/*`";
    assert_eq!(refused(&project), [message, "--> apps/shop/src/main.ts:1:25", note]);
    project.write("rt.toml", format!("{ROOT}{}", rule.replace("modules/*", "modules/old")).as_bytes());
    accepted(&project);
}

#[test]
fn packages_that_import_each_other_are_refused_once() {
    let project = shop();
    project.write("apps/shop/src/mod.ts", b"export const name = \"shop\";\n");
    let catalog = std::fs::read_to_string(project.0.join("modules/catalog/rt.toml")).expect("the manifest");
    let needs = catalog.replace("[dependencies]\n", "[dependencies]\n\"@shop/shop\" = { workspace = true }\n");
    project.write("modules/catalog/rt.toml", needs.as_bytes());
    let db = "import { name } from \"@shop/shop\";\nexport const table = name;\n";
    project.write("modules/catalog/src/infra/db.ts", db.as_bytes());
    let wanted = [
        "error[module::package-cycle]: the packages import each other: `@shop/catalog` → `@shop/shop` → `@shop/catalog`",
        "--> modules/catalog/src/infra/db.ts:1:22",
        "= note: `@shop/catalog` imports `@shop/shop` in modules/catalog/src/infra/db.ts:1",
        "= note: `@shop/shop` imports `@shop/catalog` in apps/shop/src/main.ts:1",
    ];
    let found = refused(&project);
    assert_eq!((found.len(), &found[0], &found[2..]), (4, &wanted[0].to_owned(), &wanted.map(str::to_owned)[2..]));
    project.write("rt.toml", format!("{ROOT}allow_cycles = true\n").as_bytes());
    accepted(&project);
}

#[test]
fn a_rule_of_a_layer_that_does_not_exist_is_a_wrong_manifest() {
    let project = shop();
    let catalog = std::fs::read_to_string(project.0.join("modules/catalog/rt.toml")).expect("the manifest");
    project.write("modules/catalog/rt.toml", catalog.replace("[\"domain\",", "[\"domian\",").as_bytes());
    let ran = project.rt_in("modules/catalog", "check");
    let message = "error[project::manifest]: `boundaries` names the layer `domian`, and the layers are: domain, infra";
    assert_eq!((ran.code, told(&ran)[0]), (78, message), "{}", ran.err);
}

#[test]
fn an_executable_has_nothing_of_the_boundaries() {
    let main = "import { one } from \"./one\";\nexport default { fetch(): number { return one(); } };\n";
    let project =
        Project::app(&[("src/main.ts", main), ("src/one.ts", "export function one(): number { return 1; }\n")]);
    crate::toolchain::install(&project);
    let built = || {
        let ran = project.rt("build --target linux-arm64");
        assert_eq!(ran.code, 0, "{}", ran.err);
        std::fs::read(project.0.join("dist/app")).expect("the executable")
    };
    let without = built();
    let rules = "\n[boundaries]\nlayers = [{ name = \"all\", path = \"src/**\" }]\n\
                 rules = [{ from = \"all\", deny = [\"rt:sql\"] }]\n";
    project.write("rt.toml", format!("{}{rules}", crate::support::MANIFEST).as_bytes());
    assert!(built() == without, "the bytes are others");
}

#[test]
fn the_tree_of_the_modules_counts_their_imports() {
    let project = shop();
    let text = "@shop/shop (apps/shop)\n  → @shop/catalog: 1 import\n@shop/catalog (modules/catalog)\n";
    assert_eq!(project.rt("tree --modules"), Ran::new(0, text, ""));
    project.write(
        "modules/catalog/src/infra/db.ts",
        b"import type { product } from \"../domain/product\";\nexport type T = typeof product;\n",
    );
    let layers = format!("{text}  infra → domain: 1 import\n");
    assert_eq!(project.rt("tree --modules --layers"), Ran::new(0, &layers, ""));
    let json = "{\"packages\":[{\"name\":\"@shop/shop\",\"path\":\"apps/shop\",\"layers\":[]},{\"name\":\"@shop/catalog\",\
                \"path\":\"modules/catalog\",\"layers\":[{\"from\":\"infra\",\"to\":\"domain\",\"imports\":1}]}],\
                \"imports\":[{\"from\":\"@shop/shop\",\"to\":\"@shop/catalog\",\"imports\":1}]}\n";
    assert_eq!(project.rt("tree --modules --layers --format json"), Ran::new(0, json, ""));
    let dot = project.rt("tree --modules --format dot").out;
    assert!(
        dot.starts_with("digraph modules {\n")
            && dot.contains("  \"@shop/shop\" -> \"@shop/catalog\" [label=\"1\"];\n")
    );
}

/// Runs git in the folder of a project, with an author of its own.
fn git(project: &Project, line: &str) {
    let mut command = std::process::Command::new("git");
    command.arg("-C").arg(&project.0).args(["-c", "user.name=Ada", "-c", "user.email=ada@example.com"]);
    command.args(["-c", "commit.gpgsign=false"]).args(line.split(' '));
    let output = command.output().expect("git runs");
    assert!(output.status.success(), "{line}: {}", String::from_utf8_lossy(&output.stderr));
}

/// Thirty packages: each one needs the one before it in its group of five.
fn thirty() -> Project {
    let project = Project::new(&[("rt.toml", ROOT), (".gitignore", ".rt/\nuser-cache/\n")]);
    for at in 0..30 {
        let before = (at % 5 > 0).then(|| format!("m{}", at - 1));
        let needs: Vec<&str> = before.iter().map(String::as_str).collect();
        project.write(&format!("modules/m{at}/rt.toml"), package(&format!("m{at}"), &needs).as_bytes());
        let import = before.map_or(String::new(), |name| format!("import \"{name}\";\n"));
        let text = format!("{import}export const n = {at};\n");
        project.write(&format!("modules/m{at}/src/mod.ts"), text.as_bytes());
    }
    project
}

#[test]
fn a_change_affects_its_member_and_those_that_need_it() {
    let project = thirty();
    assert_eq!(project.rt("check --boundaries").code, 0);
    git(&project, "init --quiet");
    git(&project, "add --all");
    git(&project, "commit --quiet --message all");
    let affected = |project: &Project| {
        let ran = project.rt("check --graph --affected HEAD");
        assert_eq!(ran.code, 0, "{}", ran.err);
        let names = ran.out.lines().filter_map(|line| line.strip_prefix("# modules/"));
        names.map(str::to_owned).collect::<Vec<_>>()
    };
    assert_eq!(affected(&project), Vec::<String>::new());
    project.write("modules/m12/src/mod.ts", b"import \"m11\";\nexport const n = 0;\n");
    assert_eq!(affected(&project), ["m12", "m13", "m14"]);
    project.write("modules/m29/src/more.ts", b"export {};\n");
    assert_eq!(affected(&project), ["m12", "m13", "m14", "m29"]);
    git(&project, "add --all");
    git(&project, "commit --quiet --message more");
    assert_eq!(project.rt("lint --affected HEAD~1").err, "linted 4 modules: nothing found\n");
    project.write("rt.toml", format!("{ROOT}exclude = []\n").as_bytes());
    assert_eq!(affected(&project).len(), 30);
    let ran = project.rt("check --affected nothing");
    assert_eq!(ran, Ran::new(78, "", "error: the repository has no commit `nothing`\n"));
}

#[test]
fn the_other_commands_take_the_members_too() {
    let project = shop();
    assert_eq!(project.rt("lint --workspace").code, 0, "{}", project.rt("lint --workspace").err);
    project.write("modules/catalog/src/testing.ts", b"export const sample=1;\n");
    let ran = project.rt("fmt --check");
    assert_eq!((ran.code, ran.out.as_str()), (1, "modules/catalog/src/testing.ts\n"), "{}", ran.err);
    assert_eq!(project.rt("fmt -p @shop/catalog"), Ran::new(0, "", "formatted 1 of 4 files\n"));
    assert_eq!(project.rt("fix -p @shop/catalog").code, 0);
    let ran = project.rt_in("apps/shop", "add @shop/catalog --dev");
    assert_eq!(ran, Ran::new(0, "", "[dev-dependencies] \"@shop/catalog\" = { workspace = true }\n"));
    let alone = Project::app(&[("src/main.ts", "export {};\n")]);
    let message = "error: `-p`, `--workspace` and `--affected` are for a workspace, and this project is not in one\n";
    assert_eq!(alone.rt("check --workspace"), Ran::new(78, "", message));
}
