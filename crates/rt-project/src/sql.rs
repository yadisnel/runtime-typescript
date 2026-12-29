//! The queries of a project against what its database said of them (036 FR-014).

use rtc_diag::{Code, Diagnostic, Span};
use rtc_sql::check::{Problem, parameters, row};
use rtc_sql::infer::{self, Field, Unknown};
use rtc_sql::kinds::Kind;
use rtc_sql::queries::Piece;
use rtc_sql::records::{Record, Records};
use rtc_sql::schema::row_type;
use rtc_types::QueryRows;
use rtc_types::intern::{Interner, Type, TypeId, well_known};
use rtc_types::numeric::Native;

use crate::analysis::Analysis;
use crate::linted::of_project;

/// A query of the project.
#[derive(Clone, Debug)]
pub struct Query {
    /// The pieces of its text.
    pub pieces: Vec<Piece>,
    /// Where it is.
    pub span: Span,
    /// Whether the program writes the type of its rows.
    pub is_typed: bool,
    /// The types of its parameters, where the program says one that a database can have.
    pub parameters: Vec<Option<Kind>>,
    /// The fields of the type of its rows, when the program writes it and all of them are of such a type.
    pub row: Option<Vec<Field>>,
}

/// The type of a program that a value has, and whether it can be `null`; none for one that no database has.
fn kind_of(types: &mut Interner, ty: TypeId) -> (Option<Kind>, bool) {
    let (mut kind, mut is_nullable) = (None, false);
    for member in types.members(ty) {
        if matches!(member, well_known::NULL | well_known::UNDEFINED) {
            is_nullable = true;
            continue;
        }
        let next = kind_of_member(types, member);
        if next.is_none() || kind.is_some() && kind != next {
            return (None, is_nullable);
        }
        kind = next;
    }
    (kind, is_nullable)
}

fn kind_of_member(types: &mut Interner, ty: TypeId) -> Option<Kind> {
    let shown = types.display(ty);
    let named = match shown.as_str() {
        "decimal" => Some(Kind::Decimal),
        "Bytes" | "Uint8Array" | "Uint8Array<ArrayBuffer>" | "Uint8Array<ArrayBufferLike>" => Some(Kind::Bytes),
        "Timestamp" | "Date" => Some(Kind::Timestamp),
        "PlainDate" => Some(Kind::PlainDate),
        "PlainTime" => Some(Kind::PlainTime),
        "PlainDateTime" => Some(Kind::PlainDateTime),
        _ => None,
    };
    if named.is_some() {
        return named;
    }
    let ty = types.expand(ty);
    Some(match types.get(ty).clone() {
        Type::Boolean | Type::BooleanLiteral(_) => Kind::Boolean,
        Type::Number | Type::NumberLiteral(_) | Type::Native(Native::F32) => Kind::F64,
        Type::Native(Native::I64 | Native::U32 | Native::U64) => Kind::I64,
        Type::Native(_) => Kind::I32,
        Type::String | Type::StringLiteral(_) | Type::Template { .. } => Kind::String,
        Type::BigInt | Type::BigIntLiteral(_) => Kind::BigInt,
        Type::EnumMember { value, .. } => return kind_of_member(types, value),
        Type::Array { element, .. } => Kind::Array(Box::new(kind_of(types, element).0?)),
        Type::Object { calls, .. } if calls.is_empty() => Kind::Json,
        _ => return None,
    })
}

fn fields_of(types: &mut Interner, ty: TypeId) -> Option<Vec<Field>> {
    let ty = types.expand(ty);
    let Type::Object { properties, .. } = types.get(ty).clone() else { return None };
    let field = |property: rtc_types::intern::Property| {
        let (kind, is_nullable) = kind_of(types, property.ty);
        Some(Field { name: property.name, kind: kind?, is_nullable: is_nullable || property.optional })
    };
    properties.into_iter().map(field).collect()
}

/// The queries of a project whose text is known.
#[must_use]
pub fn queries(analysis: &Analysis) -> Vec<Query> {
    let program = &analysis.checked.program;
    let found = rt_lint::queries(program, &of_project(analysis, &[]));
    if found.is_empty() {
        return Vec::new();
    }
    let types = &mut program.types.clone();
    let query = |query: rt_lint::Query| {
        let mut parameters = Vec::new();
        let piece = |piece| match piece {
            rt_lint::Piece::Text(text) => Piece::Text(text),
            rt_lint::Piece::Name(name) => Piece::Name(name),
            rt_lint::Piece::Value(ty) => {
                parameters.push(ty.and_then(|ty| kind_of(types, ty).0));
                Piece::Value
            }
        };
        let pieces = query.pieces.into_iter().map(piece).collect();
        let is_typed = query.row.is_some();
        let row = query.row.and_then(|row| fields_of(types, row));
        Query { pieces, span: query.span, is_typed, parameters, row }
    };
    found.into_iter().map(query).collect()
}

/// The type of the rows that a record gives to a query that writes none; none for a query without rows.
fn inferred(record: &Record) -> Option<Result<String, String>> {
    if record.columns.is_empty() {
        return None;
    }
    let why = |why: &str| format!("the rows of this query need a type: {why}");
    Some(match infer::row(record) {
        Ok(fields) => row_type(&fields).ok_or_else(|| why("one of its columns has a JSON value")),
        Err(Unknown::Kind(name)) => Err(why(&format!("the database says no type of a program for `{name}`"))),
        Err(Unknown::Twice(name)) => Err(why(&format!("it gives two columns `{name}`"))),
    })
}

/// The rows of the queries that write no type, by the place of their module among those with types.
pub(crate) fn rows(records: &Records, analysis: &Analysis) -> QueryRows {
    let row = |query: Query| {
        let row = inferred(records.of(&query.pieces)?)?.ok()?;
        let file = analysis.typed.iter().position(|id| *id == query.span.file)?;
        Some(((file, query.span.start), row))
    };
    queries(analysis).into_iter().filter(|query| !query.is_typed).filter_map(row).collect()
}

fn code_of(problem: &Problem) -> Code {
    if matches!(problem, Problem::Parameter { .. }) { Code::SqlParamType } else { Code::SqlRowMismatch }
}

/// What is wrong in the queries of a project with records. One without them has none.
pub(crate) fn problems(records: &Records, analysis: &Analysis) -> Vec<Diagnostic> {
    if records.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for query in queries(analysis) {
        let Some(record) = records.of(&query.pieces) else {
            let message = "the records of the database do not have this query";
            out.push(Code::SqlNotPrepared.diagnostic(message).at(query.span, ""));
            continue;
        };
        let mut found = parameters(record, &query.parameters);
        found.extend(query.row.iter().flat_map(|fields| row(record, fields)));
        if !query.is_typed
            && let Some(Err(why)) = inferred(record)
        {
            out.push(Code::SqlRowMismatch.diagnostic(why).at(query.span, ""));
        }
        out.extend(found.iter().map(|one| code_of(one).diagnostic(one.to_string()).at(query.span, "")));
    }
    out
}
