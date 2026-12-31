//! The module with the routes of a program, as the declarations for the editor have it.

use std::fs;
use std::path::PathBuf;

use rt_project::disk::Disk;
use rt_project::links;
use rt_project::project::Project;

const MANIFEST: &str = "[package]\nname = \"a\"\nversion = \"1.0.0\"\n";

/// The module of a project with the files `routes`, all of them empty, and `manifest`.
fn module(name: &str, manifest: &str, routes: &[&str]) -> Option<String> {
    let folder: PathBuf = std::env::temp_dir().join(format!("rt-links-{name}-{}", std::process::id()));
    fs::create_dir_all(&folder).expect("the folder");
    for route in routes {
        let file = folder.join("src/routes").join(route);
        fs::create_dir_all(file.parent().expect("a folder")).expect("the folder");
        fs::write(file, "").expect("the file");
    }
    let place = folder.canonicalize().expect("the folder").join("rt.toml");
    let project = Project::of(&place, &format!("{MANIFEST}{manifest}")).expect("a project");
    let text = links::of(&project, &Disk).expect("the routes");
    fs::remove_dir_all(&folder).expect("the folder");
    text
}

#[test]
fn a_host_of_the_manifest_has_a_folder_of_routes() {
    let folder = std::env::temp_dir().join(format!("rt-hosts-{}", std::process::id()));
    let of_host = folder.join("src/routes/(host=a.example)");
    fs::create_dir_all(&of_host).expect("the folder");
    fs::write(of_host.join("index.ts"), "").expect("the file");
    let place = folder.canonicalize().expect("the folder").join("rt.toml");
    let codes = |hosts: &str| {
        let project = Project::of(&place, &format!("{MANIFEST}[routing]\nhosts = [{hosts}]\n")).expect("a project");
        let found = project.entries(&Disk, &project.context().expect("the packages")).diagnostics;
        found.iter().map(|one| one.code).collect::<Vec<_>>()
    };
    assert_eq!(codes("\"b.example\", \"a.example\""), [""; 0]);
    assert_eq!(codes("\"b.example\""), ["route::host"]);
    fs::remove_dir_all(&folder).expect("the folder");
}

#[test]
fn each_pattern_has_its_parameters_and_its_addresses() {
    let routes = [
        "index.tsx",
        "blog/[slug].tsx",
        "users/[id]/orders.ts",
        "docs/[[...path]].tsx",
        "a`b/index.tsx",
        "sitemap.ts",
        "(host=a.example)/blog/[slug].tsx",
    ];
    let text = module("all", "[routing]\nbase_path = \"/app\"\nhosts = [\"a.example\"]\n", &routes).expect("routes");
    let body = &text[text.find("export interface").expect("the parameters")..];
    let expected = "\
export interface RouteParams {
  readonly \"/\": NoParams;
  readonly \"/a`b\": NoParams;
  readonly \"/blog/:slug\": { readonly slug: RouteValue };
  readonly \"/docs\": NoParams;
  readonly \"/docs/*path\": { readonly path: readonly RouteValue[] };
  readonly \"/sitemap.xml\": NoParams;
  readonly \"/users/:id/orders\": { readonly id: RouteValue };
}
";
    assert!(body.starts_with(expected), "{text}");
    let expected = "\
export type RoutePath =
  | \"/\"
  | \"/a`b\"
  | `/blog/${string}`
  | \"/docs\"
  | `/docs/${string}`
  | \"/sitemap.xml\"
  | `/users/${string}/orders`;
";
    assert!(text.contains(expected), "{text}");
    let lines: Vec<&str> = text.lines().filter(|line| line.starts_with("export const ")).collect();
    let constants = ["export const BASE_PATH: string = \"/app\";", "export const ROUTER: string = \"\";"];
    assert_eq!(lines, constants, "{text}");
}

#[test]
fn a_program_without_routes_has_the_module_of_the_library() {
    assert_eq!(module("none", "", &[]), None);
}

#[test]
fn a_program_without_routes_has_its_base_path_and_any_address() {
    let text = module("base", "[routing]\nbase_path = \"/app\"\n", &[]).expect("a base path");
    for line in [
        "export type RoutePattern = string;",
        "export type ParamsOf<P extends RoutePattern> = P extends string ? object : never;",
        "export type RoutePath = string;",
        "export const BASE_PATH: string = \"/app\";",
        "export const ROUTER: string = \"\";",
    ] {
        assert!(text.lines().any(|one| one == line), "{line}: {text}");
    }
}

#[test]
fn what_a_program_without_routes_has_is_what_the_library_says() {
    let library = include_str!("../../../std/ui/routes.ts");
    let text = module("same", "[routing]\nbase_path = \"/app\"\n", &[]).expect("a base path");
    let code = |text: &str| -> Vec<String> {
        text.lines().filter(|line| line.starts_with("export")).map(|line| line.replace("/app", "")).collect()
    };
    assert_eq!(code(&text), code(library));
}
