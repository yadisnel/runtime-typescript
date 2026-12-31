//! The database that a program opens, and how rt opens it.

use rtc_swc::ast::{Callee, Expr, ModuleDecl};
use rtc_syntax::walk::{Visit, walk_expr};

use super::table::Dialect;
use crate::data::facts::{Key, Origin, origin};
use crate::data::reader::{Reader, literal};
use crate::place::Imports;
use crate::react::values::{member, peeled};
use crate::source::words;

/// The name of the database of rt when the client of the library stays.
pub const BESIDE: &str = "database";

/// The database of a program: its constant, and the text that opens it in rt.
pub struct Client {
    pub key: Key,
    pub text: String,
    /// The module and its name that the text needs, such as `rt:postgres`.
    pub module: &'static str,
    pub has_environment: bool,
    /// The file of SQLite, for `rt.toml`.
    pub path: Option<String>,
}

impl Client {
    /// The client of a database whose address is the expression `address`.
    pub fn of(key: &Key, dialect: Dialect, address: &str, has_environment: bool, path: Option<String>) -> Self {
        let (module, function) = match dialect {
            Dialect::Postgres => ("rt:postgres", "postgres.connect"),
            Dialect::Mysql => ("rt:mysql", "mysql.connect"),
            Dialect::Sqlite => ("rt:sqlite", "sqlite.open"),
        };
        Self { key: key.clone(), text: format!("{function}({address})"), module, has_environment, path }
    }

    /// The statements that open it, in the place of its constant or after it.
    pub fn opened(&self, is_whole: bool) -> String {
        let name = if is_whole { self.key.name.as_str() } else { BESIDE };
        let text = format!("export const {name} = {};\nuseDatabase({name});\n", self.text);
        if is_whole { text } else { format!("\n{text}") }
    }

    /// Adds the imports of those statements.
    pub fn needs(&self, out: &mut Imports) {
        let mut add = |from: &str, name: &str| {
            let _ = out.entry(from.to_owned()).or_default().insert(name.to_owned());
        };
        add("rt:sql", "useDatabase");
        add(self.module, self.module.trim_start_matches("rt:"));
        if self.has_environment {
            add("rt:config", "env");
        }
    }
}

/// Whether a declaration only takes or gives names of other files.
pub fn is_passed(own: &ModuleDecl) -> bool {
    match own {
        ModuleDecl::Import(_) | ModuleDecl::ExportNamed(_) | ModuleDecl::ExportAll(_) => true,
        ModuleDecl::ExportDefaultExpr(own) => matches!(own.expr.as_ref(), Expr::Ident(_)),
        _ => false,
    }
}

/// The first value in an expression, or in the constants of its file that it names, that `of` takes.
fn within<'r, T>(
    reader: Reader<'r, '_>,
    (file, is_table): (usize, &impl Fn(&Key) -> bool),
    expr: &'r Expr,
    of: &impl Fn(&'r Expr) -> Option<T>,
) -> Option<T> {
    struct All<'e>(Vec<&'e Expr>);
    impl<'v> Visit<'v> for All<'v> {
        fn expr(&mut self, expr: &'v Expr) {
            self.0.push(expr);
            walk_expr(self, expr);
        }
    }
    let mut all = All(Vec::new());
    all.expr(expr);
    all.0.iter().copied().find_map(of).or_else(|| {
        let named = all.0.iter().filter_map(|own| reader.constant(file, own));
        // A connection names no other one.
        named.filter(|key| key.file == file && !is_table(key)).find_map(|key| {
            let value = reader.facts[file].consts[&key.name].value;
            let mut all = All(Vec::new());
            all.expr(value);
            all.0.iter().copied().find_map(of)
        })
    })
}

/// The constants of the file of a client that only it uses, which are the connections of its driver.
pub fn drivers(reader: Reader<'_, '_>, client: &Key) -> Vec<String> {
    let (module, facts) = (&reader.modules[client.file], &reader.facts[client.file]);
    let all = words(module.text, &module.ast, &module.comments);
    // The rest of the file, in the same places.
    let mut rest = module.text.to_owned();
    let at = facts.consts[&client.name].at.clone();
    rest.replace_range(at.clone(), &" ".repeat(at.len()));
    let rest = words(&rest, &module.ast, &module.comments);
    let is_driver = |name: &str| {
        let own = &facts.consts[name];
        let first = match peeled(own.value) {
            Expr::New(own) => Some(own.callee.as_ref()),
            Expr::Call(own) => match &own.callee {
                Callee::Expr(own) => Some(own.as_ref()),
                _ => None,
            },
            _ => None,
        };
        let Some(Expr::Ident(first)) = first.map(peeled) else { return false };
        let is_of_package = matches!(origin(reader.facts, client.file, &first.sym), Some(Origin::Package(..)));
        // The rest only declares it.
        is_of_package && !own.is_exported && rest.get(name) == Some(&1) && all.get(name) > Some(&1)
    };
    let mut all: Vec<String> = facts.consts.keys().filter(|name| is_driver(name)).cloned().collect();
    all.sort_unstable();
    all
}

/// How rt opens the database of a client.
pub fn opened(
    reader: Reader<'_, '_>,
    key: &Key,
    given: &Expr,
    dialect: Dialect,
    is_table: &impl Fn(&Key) -> bool,
) -> Option<Client> {
    let environment = |expr: &Expr| {
        let (object, name) = member(peeled(expr))?;
        let (process, env) = member(peeled(object))?;
        let is_it = env == "env" && matches!(peeled(process), Expr::Ident(own) if &*own.sym == "process");
        is_it.then_some(name)
    };
    let name = within(reader, (key.file, is_table), given, &environment);
    let address = within(reader, (key.file, is_table), given, &|own| {
        let own = literal(own)?;
        let is_address = if dialect == Dialect::Sqlite { !own.is_empty() } else { own.contains("://") };
        is_address.then(|| own.trim_start_matches("file:").to_owned())
    });
    let (address, path) = match (&name, address) {
        (Some(name), _) => (format!("env.require({name:?})"), "app.db".to_owned()),
        (None, Some(path)) => (format!("{path:?}"), path),
        (None, None) => return None,
    };
    let path = (dialect == Dialect::Sqlite).then_some(path);
    Some(Client::of(key, dialect, &address, name.is_some(), path))
}
