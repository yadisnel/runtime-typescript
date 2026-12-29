//! The rows of the queries of `rt:sql` that write no type, which the caller of the checker knows from what the database
//! said (036 FR-014).

use rtc_swc::ast::{Decl, ModuleItem, Stmt, TaggedTpl, TsType};

use crate::binder::{Checker, offset};
use crate::intern::TypeId;
use crate::{File, QueryRows, parse};

/// The type that `text` writes.
fn type_in(text: &str) -> Option<TsType> {
    let module = parse(&File { name: "query-row.ts", text: &format!("type Row = {text};") })?;
    module.body.into_iter().find_map(|item| match item {
        ModuleItem::Stmt(Stmt::Decl(Decl::TsTypeAlias(alias))) => Some(*alias.type_ann),
        _ => None,
    })
}

impl Checker {
    pub(crate) fn declare_query_rows(&mut self, rows: &QueryRows) {
        let read = |text: &str| type_in(text).expect("the type of the rows of a query parses");
        self.declared.query_rows = rows.iter().map(|(place, text)| (*place, read(text))).collect();
    }

    /// The type of the rows of a query, as the list of type arguments that its tag takes.
    pub(crate) fn query_row(&mut self, query: &TaggedTpl) -> Vec<TypeId> {
        let row = self.declared.query_rows.get(&(self.file, offset(query.span.lo))).cloned();
        row.iter().map(|row| self.resolve(row)).collect()
    }
}
