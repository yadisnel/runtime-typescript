//! The texts that an argument of a call may be: the keys of the messages of `rt:i18n` (049), and the literals of any other
//! parameter.

use rtc_swc::ast::{Expr, MemberProp};
use rtc_types::intern::{Type, TypeId};
use rtc_types::ir::Program;

/// The method that takes the key of a message, and the start of the type that has it.
const TRANSLATE: (&str, &str) = ("t", "Messages<");
/// How many keys a path has at most: the type of a tree may name itself.
const DEEPEST: usize = 8;

/// The texts that the first argument of a call of `callee`, of the module of `file`, may be.
#[must_use]
pub fn texts(program: &Program, file: usize, callee: &Expr) -> Option<Vec<String>> {
    let types = &program.types;
    if let Expr::Member(member) = callee
        && matches!(&member.prop, MemberProp::Ident(name) if *name.sym == *TRANSLATE.0)
    {
        let ty = program.type_of(file, &member.obj)?;
        if let Some((_, args)) = types.reference_of(ty)
            && types.display(ty).starts_with(TRANSLATE.1)
        {
            let mut found = Vec::new();
            keys(program, *args.first()?, "", &mut found);
            return Some(found);
        }
    }
    let Type::Object { calls, .. } = types.get(program.type_of(file, callee)?) else { return None };
    let each = types.members(calls.first()?.params.first()?.ty);
    let literals = each.into_iter().filter_map(|ty| match types.get(ty) {
        Type::StringLiteral(text) => Some(text.clone()),
        _ => None,
    });
    Some(literals.collect())
}

/// Adds the paths of the texts of a tree, with a point between their keys.
fn keys(program: &Program, tree: TypeId, path: &str, found: &mut Vec<String>) {
    let types = &program.types;
    if path.split('.').count() > DEEPEST {
        return;
    }
    let body = match types.get(tree) {
        Type::Instance { generic, .. } => types.generic_body(*generic),
        _ => tree,
    };
    for property in types.declared_properties(body) {
        let path = if path.is_empty() { property.name } else { format!("{path}.{}", property.name) };
        if matches!(types.get(property.ty), Type::Object { .. } | Type::Instance { .. }) {
            keys(program, property.ty, &path, found);
        } else {
            found.push(path);
        }
    }
}
