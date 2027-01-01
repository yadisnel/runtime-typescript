//! The parameters of the routes, whose names are those of their files: a rename of one moves the file too.

use rt_json_core::{Object, Value};
use rt_lint::names::Kind;
use rtc_diag::{Edit, Origin, Span};
use rtc_swc::ast::{
    Expr, ModuleDecl, ModuleItem, Str, TsEntityName, TsType, TsTypeElement, TsTypeParamInstantiation, TsTypeRef,
};
use rtc_syntax::imports::{import_calls, import_source, import_types};
use rtc_syntax::walk::{self, Visit};

use crate::handlers::{UriOf, bytes_of, workspace_edit};
use crate::language::Checked;
use crate::message::object;
use crate::names::{Place, Unit, Units};

/// The folder of the routes.
const ROUTES: &str = "src/routes/";
/// The type of the context of a request, whose first argument has the parameters of the route.
const CONTEXT: (&str, &str) = ("rt:http", "Ctx");
/// What the name of a file or a folder has around its parameter: one, the rest of the path, and the rest or nothing.
const FORMS: [(&str, &str); 3] = [("[[...", "]]"), ("[...", "]"), ("[", "]")];

/// A file or a folder of the routes that changes its name.
#[derive(Debug)]
pub struct Move {
    /// Its path, from the folder of the project.
    pub from: String,
    /// The new one.
    pub to: String,
    /// The declarations of the parameter in the files that it moves.
    pub roots: Vec<Place>,
}

/// The declarations of a parameter with a name in the contexts of a module.
struct Declared<'a, 'u> {
    unit: &'u Unit<'a>,
    name: &'u str,
    found: Vec<Place>,
}

impl Declared<'_, '_> {
    fn is_context(&self, reference: &TsTypeRef) -> bool {
        let TsEntityName::Ident(name) = &reference.type_name else { return false };
        let binding = self.unit.names.binding(name).map(|binding| &binding.kind);
        matches!(binding, Some(Kind::Import { module, name: Some(name) }) if (*module, *name) == CONTEXT)
    }

    fn members(&mut self, arguments: &TsTypeParamInstantiation) {
        let Some(TsType::TsTypeLit(literal)) = arguments.params.first().map(|ty| &**ty) else { return };
        for member in &literal.members {
            if let TsTypeElement::TsPropertySignature(property) = member
                && let Expr::Ident(key) = &*property.key
                && *key.sym == *self.name
            {
                self.found.push(Place::of(self.unit.source, key));
            }
        }
    }
}

impl<'a> Visit<'a> for Declared<'_, '_> {
    fn ts_type(&mut self, ty: &'a TsType) {
        if let TsType::TsTypeRef(reference) = ty
            && let Some(arguments) = &reference.type_params
            && self.is_context(reference)
        {
            self.members(arguments);
        }
        walk::walk_type(self, ty);
    }
}

fn declared(unit: &Unit<'_>, name: &str) -> Vec<Place> {
    let mut found = Declared { unit, name, found: Vec::new() };
    walk::walk_module(&mut found, unit.ast);
    found.found
}

/// The name of a file or a folder with its parameter `old` as `new`; none when it has not that one.
fn renamed(part: &str, old: &str, new: &str) -> Option<String> {
    let of = |(open, close): (&str, &str)| {
        let rest = part.strip_prefix(open)?.strip_prefix(old)?.strip_prefix(close)?;
        (rest.is_empty() || rest.starts_with('.')).then(|| [open, new, close, rest].concat())
    };
    FORMS.into_iter().find_map(of)
}

/// The path of the file or the folder that says the parameter `old` in the path of a route, and that path with `new`.
fn moved(path: &str, old: &str, new: &str) -> Option<(String, String)> {
    let parts: Vec<&str> = path.split('/').collect();
    let (at, part) = parts.iter().enumerate().find_map(|(at, part)| Some((at, renamed(part, old, new)?)))?;
    let with = |last: &str| parts[..at].iter().copied().chain([last]).collect::<Vec<_>>().join("/");
    Some((with(parts[at]), with(&part)))
}

/// Whether a path is the file or the folder `from`, or one inside it.
fn is_inside(from: &str, path: &str) -> bool {
    path.strip_prefix(from).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// What moves when the name declared at `root` changes to `new`; none when it is not a parameter of a route.
#[must_use]
pub fn moves(project: &Checked, root: Place, new: &str) -> Option<Move> {
    let units = Units::of(project.analysis.as_ref()?);
    let source = &project.sources[root.source];
    let old = source.text.get(root.start as usize..root.end as usize)?;
    let is_own = source.origin == Origin::Project && source.path.starts_with(ROUTES);
    if !is_own || !declared(units.0.get(&root.source)?, old).contains(&root) {
        return None;
    }
    let (from, to) = moved(&source.path, old, new)?;
    let inside = units.0.values().filter(|unit| {
        let source = &project.sources[unit.source];
        source.origin == Origin::Project && is_inside(&from, &source.path)
    });
    let mut roots: Vec<Place> = inside.flat_map(|unit| declared(unit, old)).collect();
    roots.sort_unstable();
    Some(Move { from, to, roots })
}

/// The texts of the modules that an import or an export names, also in an expression or in a type.
fn specifiers<'a>(unit: &Unit<'a>) -> Vec<&'a Str> {
    let of = |item: &'a ModuleItem| match item {
        ModuleItem::ModuleDecl(ModuleDecl::Import(import)) => Some(&*import.src),
        ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(export)) => export.src.as_deref(),
        ModuleItem::ModuleDecl(ModuleDecl::ExportAll(export)) => Some(&*export.src),
        _ => None,
    };
    let calls = import_calls(unit.ast).into_iter().filter_map(import_source);
    let types = import_types(unit.ast).into_iter().map(|import| &import.arg);
    unit.ast.body.iter().filter_map(of).chain(calls).chain(types).collect()
}

impl Move {
    /// The imports of the project that say the name of what moves, with the new one.
    fn imports(&self, project: &Checked) -> Vec<Edit> {
        let name = |path: &str| path.rsplit('/').next().unwrap_or_default().to_owned();
        let stem = |name: &str| name.split_once(']').map_or(String::new(), |(stem, _)| format!("{stem}]"));
        let (old, new) = (stem(&name(&self.from)), stem(&name(&self.to)));
        let units = project.analysis.as_ref().map(Units::of);
        let mut found = Vec::new();
        for unit in units.iter().flat_map(|units| units.0.values()) {
            if project.sources[unit.source].origin != Origin::Project {
                continue;
            }
            for specifier in specifiers(unit) {
                let bytes = bytes_of(specifier);
                let text = &project.sources[unit.source].text[bytes.clone()];
                let target = specifier.value.as_str().and_then(|text| unit.imports.get(text));
                let is_moved = target.is_some_and(|target| is_inside(&self.from, &project.sources[*target].path));
                if is_moved && text.contains(&old) {
                    let edge = |byte: usize| u32::try_from(byte).unwrap_or(u32::MAX);
                    let span = Span { file: unit.source, start: edge(bytes.start), end: edge(bytes.end) };
                    found.push(Edit { span, text: text.replace(&old, &new) });
                }
            }
        }
        found.sort_by_key(|edit| (edit.span.file, edit.span.start));
        found
    }

    /// Whether the new path has something already.
    #[must_use]
    pub fn is_taken(&self, project: &Checked) -> bool {
        project.folder().join(&self.to).exists() || project.sources.iter().any(|source| source.path == self.to)
    }

    /// The `WorkspaceEdit` that makes some edits and then moves the file or the folder.
    #[must_use]
    pub fn written(&self, project: &Checked, edits: Vec<Edit>, uri: UriOf<'_>) -> Value {
        let edits: Vec<Edit> = edits.into_iter().chain(self.imports(project)).collect();
        let written = workspace_edit(project, &edits, uri);
        let files = written.get("changes").and_then(Value::as_object);
        let texts = files.into_iter().flat_map(Object::iter).map(|(uri, edits)| {
            let document = object([("uri", uri.into()), ("version", Value::Null)]);
            object([("textDocument", document), ("edits", edits.clone())])
        });
        let of = |path: &str| uri(&project.folder().join(path).to_string_lossy());
        let moved = [("kind", "rename".into()), ("oldUri", of(&self.from).into()), ("newUri", of(&self.to).into())];
        object([("documentChanges", Value::Array(texts.chain([object(moved)]).collect()))])
    }
}

#[cfg(test)]
mod tests {
    use super::moved;

    #[test]
    fn the_first_part_with_the_parameter_moves() {
        let of = |path| moved(path, "id", "user");
        let pair = |from: &str, to: &str| Some((from.to_owned(), to.to_owned()));
        assert_eq!(of("src/routes/[id].ts"), pair("src/routes/[id].ts", "src/routes/[user].ts"));
        assert_eq!(of("src/routes/a/[id]/posts/[post].tsx"), pair("src/routes/a/[id]", "src/routes/a/[user]"));
        assert_eq!(of("src/routes/[...id].ts"), pair("src/routes/[...id].ts", "src/routes/[...user].ts"));
        assert_eq!(of("src/routes/[[...id]].ts"), pair("src/routes/[[...id]].ts", "src/routes/[[...user]].ts"));
        assert_eq!((of("src/routes/id.ts"), of("src/routes/[identity].ts")), (None, None));
    }
}
