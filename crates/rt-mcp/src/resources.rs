//! The project as resources with the scheme `rt://` (FR-008).

use rt_json_core::{Object, Value, to_string};
use rt_lsp::message::object;
use rt_lsp::uri::decoded;
use rt_names::MANIFEST_FILE;

use crate::project::Host;
use crate::{docs, functions, tools};

/// How the documentation of a module starts.
const DOCS: &str = "rt://docs/";
const JSON: &str = "application/json";

/// A resource with an address of its own.
struct Resource {
    uri: &'static str,
    name: &'static str,
    description: &'static str,
    kind: &'static str,
    read: fn(&Host) -> Result<String, String>,
}

const RESOURCES: &[Resource] = &[
    Resource {
        uri: "rt://routes",
        name: "routes",
        description: "The routes of the project, with their methods and their files.",
        kind: JSON,
        read: |host| tools::routes(host, &Object::new()).map(|value| text(&value)),
    },
    Resource {
        uri: "rt://server-functions",
        name: "server-functions",
        description: "The server functions of the project, with their types and their files.",
        kind: JSON,
        read: |host| functions::listed(host, &Object::new()).map(|value| text(&value)),
    },
    Resource {
        uri: "rt://config",
        name: "config",
        description: "The manifest of the project, `rt.toml`.",
        kind: "application/toml",
        read: manifest,
    },
    Resource {
        uri: "rt://diagnostics",
        name: "diagnostics",
        description: "What `rt check` finds in the project now.",
        kind: JSON,
        read: |host| tools::check(host, &Object::new()).map(|value| text(&value)),
    },
];

/// Why a resource is not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unread {
    /// There is none with that address.
    Unknown,
    /// The project cannot be read.
    Failed(String),
}

fn text(value: &Value) -> String {
    to_string(value).unwrap_or_default()
}

/// The manifest is read as it is, also when it is wrong.
fn manifest(host: &Host) -> Result<String, String> {
    let path = rt_project::project::Project::path(&host.folder, host.manifest.as_deref());
    let path = path.map_err(|error| crate::project::why(&error))?;
    std::fs::read_to_string(&path).map_err(|error| format!("cannot read `{MANIFEST_FILE}`: {error}"))
}

/// The answer to `resources/list`.
#[must_use]
pub fn listed() -> Value {
    let one = |resource: &Resource| {
        object([
            ("uri", resource.uri.into()),
            ("name", resource.name.into()),
            ("description", resource.description.into()),
            ("mimeType", resource.kind.into()),
        ])
    };
    object([("resources", Value::Array(RESOURCES.iter().map(one).collect()))])
}

/// The answer to `resources/templates/list`.
#[must_use]
pub fn templates() -> Value {
    let docs = object([
        ("uriTemplate", format!("{DOCS}{{module}}").into()),
        ("name", "docs".into()),
        (
            "description",
            "The symbols of a module: `rt:http`, the path of a file as `src/total.ts`, or `global` for what needs no import."
                .into(),
        ),
        ("mimeType", JSON.into()),
    ]);
    object([("resourceTemplates", Value::Array(vec![docs]))])
}

/// The answer to `resources/read`.
///
/// # Errors
///
/// When there is no such resource, or the project cannot be read.
pub fn read(host: &Host, uri: &str) -> Result<Value, Unread> {
    let (kind, text) = if let Some(module) = uri.strip_prefix(DOCS) {
        let module = decoded(module).ok_or(Unread::Unknown)?;
        let found = docs::search(host, "", Some(&module), usize::MAX).map_err(|error| match error {
            docs::Unfound::Module => Unread::Unknown,
            docs::Unfound::Project(why) => Unread::Failed(why),
        })?;
        (JSON, text(&found))
    } else {
        let resource = RESOURCES.iter().find(|resource| resource.uri == uri).ok_or(Unread::Unknown)?;
        (resource.kind, (resource.read)(host).map_err(Unread::Failed)?)
    };
    let content = object([("uri", uri.into()), ("mimeType", kind.into()), ("text", text.into())]);
    Ok(object([("contents", Value::Array(vec![content]))]))
}
