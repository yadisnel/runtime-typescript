//! The steps of common tasks, with the files that the conventions of rt give them (FR-008).

use rt_json_core::{Object, Value};
use rt_lsp::message::object;
use rtc_resolve::routes::patterns;

use crate::project::{Host, why};
use crate::shape::{Field, Shape};

/// A task that a person asks an agent for.
#[derive(Debug)]
pub struct Prompt {
    /// Its name.
    pub name: &'static str,
    title: &'static str,
    description: &'static str,
    /// What it needs to know.
    arguments: &'static [Field],
    steps: fn(&Host, &str) -> Result<String, String>,
}

/// Every task.
pub const PROMPTS: &[Prompt] = &[
    Prompt {
        name: "add-route",
        title: "Add a route",
        description: "The file and the steps of a new route of the server.",
        arguments: &[Field::needed("path", Shape::Text, "The path of its URL, with its parameters, as `/users/:id`.")],
        steps: route,
    },
    Prompt {
        name: "add-module",
        title: "Add a module",
        description: "The file and the steps of a new module of the project.",
        arguments: &[Field::needed("name", Shape::Text, "Its path in `src/` without the extension, as `lib/prices`.")],
        steps: module,
    },
];

impl Prompt {
    /// What the client knows of it.
    #[must_use]
    pub fn listed(&self) -> Value {
        let argument = |field: &Field| {
            object([
                ("name", field.name.into()),
                ("description", field.help.into()),
                ("required", field.required.into()),
            ])
        };
        object([
            ("name", self.name.into()),
            ("title", self.title.into()),
            ("description", self.description.into()),
            ("arguments", Value::Array(self.arguments.iter().map(argument).collect())),
        ])
    }

    /// Its steps, as the message of a person.
    ///
    /// # Errors
    ///
    /// Why it cannot be done with these arguments.
    pub fn get(&self, host: &Host, arguments: &Object) -> Result<Value, String> {
        let given = Value::Object(arguments.clone());
        if let Some(wrong) = Shape::Record(self.arguments).refuse(&given, "the arguments") {
            return Err(wrong);
        }
        let value = self.arguments.first().and_then(|field| arguments.get(field.name)).and_then(Value::as_str);
        let content =
            object([("type", "text".into()), ("text", (self.steps)(host, value.unwrap_or_default())?.into())]);
        let message = object([("role", "user".into()), ("content", content)]);
        Ok(object([("description", self.description.into()), ("messages", Value::Array(vec![message]))]))
    }
}

/// The path under `src/routes/`, without extension, of the file that serves `path`; none when no file can.
fn stem(path: &str) -> Option<String> {
    let rest = path.strip_prefix('/')?;
    let segments = rest.split('/').map(|segment| match segment.split_at_checked(1) {
        Some((":", name)) => format!("[{name}]"),
        Some(("*", name)) => format!("[...{name}]"),
        _ => segment.to_owned(),
    });
    let stem = if rest.is_empty() { "index".to_owned() } else { segments.collect::<Vec<_>>().join("/") };
    let named = |segment: &str| {
        let name = segment.strip_prefix([':', '*']).unwrap_or(segment);
        !name.is_empty()
            && name.chars().all(|c| c.is_alphanumeric() || "-_.~".contains(c))
            && !name.trim_matches('.').is_empty()
    };
    let ends = |segment: &str| !segment.starts_with('*') || rest.ends_with(segment);
    let is_right = rest.is_empty() || rest.split('/').all(|segment| named(segment) && ends(segment));
    (is_right && patterns(&stem) == [path]).then_some(stem)
}

/// The names of the parameters of a path.
fn parameters(path: &str) -> Vec<&str> {
    path.split('/').filter_map(|segment| segment.strip_prefix([':', '*'])).collect()
}

/// A path without the names of its parameters: two routes with the same one are duplicates.
fn unnamed(path: &str) -> Vec<&str> {
    path.split('/').map(|segment| if segment.starts_with([':', '*']) { &segment[..1] } else { segment }).collect()
}

fn route(host: &Host, path: &str) -> Result<String, String> {
    let stem = stem(path).ok_or_else(|| {
        format!("`{path}` is not the path of a route: it starts with `/` and its parameters are `:id`, or `*rest` at the end")
    })?;
    let (_, routes) = host.routes()?;
    if let Some(taken) = routes.iter().find(|route| route.host.is_none() && unnamed(&route.pattern) == unnamed(path)) {
        return Err(format!("`{}` serves `{}` already", taken.file, taken.pattern));
    }
    let given = parameters(path).into_iter().map(|name| format!("{name}: string")).collect::<Vec<_>>().join("; ");
    let context = if given.is_empty() { "Ctx".to_owned() } else { format!("Ctx<{{ {given} }}>") };
    Ok(format!(
        "Add the route `{path}` to this rt project.\n\n\
         1. Read the resource `rt://routes`. Two routes cannot have the same path, whatever the names of their \
         parameters are.\n\
         2. Write `src/routes/{stem}.ts` for an endpoint, or `src/routes/{stem}.tsx` for a page. The place of the file \
         is the path of the route, so it needs no other registration.\n\
         3. An endpoint exports one function for each method, with the name of the method (`GET`, `POST`, `PUT`, \
         `PATCH`, `DELETE`). It takes `ctx: {context}` and returns a `Response`, or a promise of one. A page exports \
         its component with `export default`.\n\
         4. Call `rt_check` and correct what it finds. `rt_fix` makes the rewrites that the diagnostics propose, and \
         `rt_explain` explains a code.\n\
         5. Call `rt_routes` and see that `{path}` is there with its methods.\n"
    ))
}

fn module(host: &Host, name: &str) -> Result<String, String> {
    let is_name = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_alphanumeric() || "-_".contains(c));
    if !name.split('/').all(is_name) {
        return Err(format!(
            "`{name}` is not the path of a module: it is written as `lib/prices`, without the extension"
        ));
    }
    let project = host.project().map_err(|error| why(&error))?;
    let file = format!("src/{name}.ts");
    if project.folder.join(&file).exists() {
        return Err(format!("`{file}` exists already"));
    }
    Ok(format!(
        "Add the module `{file}` to this rt project.\n\n\
         1. Call `rt_docs` with what the module is for. The project or the standard library may have it already.\n\
         2. Write `{file}` with named exports. Give each exported function the types of its parameters and of its \
         result, and a `/** … */` that says what it does, which is what `rt_docs` finds.\n\
         3. Import it from the modules that use it with a relative path without the extension. A module that no entry \
         point reaches is not in the executable.\n\
         4. Write its test in `tests/{name}.test.ts`, with `rt:test`.\n\
         5. Call `rt_check` with `{file}` and correct what it finds. `rt_fix` makes the rewrites that \
         the diagnostics propose, and `rt_explain` explains a code.\n"
    ))
}
