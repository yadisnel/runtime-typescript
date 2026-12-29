//! What an editor shows of the rules of a workspace: each one broken in the text of the editor, over files that keep it
//! (059 SC-004).

use crate::support::Project;

const ROOT: &str = "[workspace]\nmembers = [\"catalog\", \"shop\"]\n";
const CATALOG: &str = r#"[package]
name = "@shop/catalog"
version = "0.1.0"

[dependencies]
"@shop/shop" = { workspace = true }

[boundaries]
layers = [{ name = "domain", path = "src/domain/**" }]
rules = [{ from = "domain", allow = ["domain"] }]
"#;
const SHOP: &str = r#"[package]
name = "@shop/shop"
version = "0.1.0"

[dependencies]
"@shop/catalog" = { workspace = true }
"#;
const MAIN: &str = "import { product } from \"@shop/catalog\";\nexport const name = product;\n";
const PRODUCT: &str = "export const product = \"tea\";\n/** @internal */\nexport const secret = 1;\n";
const DATABASE: &str = "export const table = \"products\";\n";

fn shop() -> Project {
    Project::new(&[
        ("rt.toml", ROOT),
        ("catalog/rt.toml", CATALOG),
        ("catalog/src/mod.ts", "export * from \"./domain/product\";\nexport * from \"./db\";\n"),
        ("catalog/src/domain/product.ts", PRODUCT),
        ("catalog/src/db.ts", DATABASE),
        ("shop/rt.toml", SHOP),
        ("shop/src/main.ts", MAIN),
        ("shop/src/mod.ts", "export const shop = 1;\n"),
    ])
}

/// The codes of the modules in a file with this text, each with the text under it.
fn found(path: &str, text: &str) -> Vec<(String, String)> {
    let project = shop();
    let found = project.session(&[(path, text)], &[]).found(&project.uri(path), text);
    found.into_iter().filter(|(code, _)| code.starts_with("module::")).collect()
}

fn one(code: &str, under: &str) -> Vec<(String, String)> {
    vec![(code.to_owned(), under.to_owned())]
}

#[test]
fn a_broken_rule_is_shown_and_goes_when_it_is_kept() {
    let path = "shop/src/main.ts";
    assert_eq!(found(path, MAIN), []);
    let text = "import { table } from \"@shop/catalog/src/db\";\nexport const name = table;\n";
    assert_eq!(found(path, text), one("module::not-exported", "\"@shop/catalog/src/db\""));
    let text = "import { secret } from \"@shop/catalog\";\nexport const name = secret;\n";
    assert_eq!(found(path, text), one("module::internal", "secret"));

    let path = "catalog/src/domain/product.ts";
    assert_eq!(found(path, PRODUCT), []);
    let text = format!("import {{ table }} from \"../db\";\nexport const other = table;\n{PRODUCT}");
    assert_eq!(found(path, &text), one("module::boundary", "\"../db\""));
}

#[test]
fn a_cycle_of_packages_is_shown_in_one_of_its_imports() {
    let project = shop();
    let database = format!("import {{ shop }} from \"@shop/shop\";\nexport const more = shop;\n{DATABASE}");
    let open = [("shop/src/main.ts", MAIN), ("catalog/src/db.ts", database.as_str())];
    let session = project.session(&open, &[]);
    let codes = open.iter().flat_map(|(path, text)| session.found(&project.uri(path), text));
    assert_eq!(codes.filter(|(code, _)| code == "module::package-cycle").count(), 1);
}
