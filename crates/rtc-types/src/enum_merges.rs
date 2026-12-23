//! Declaration merging of enums (007 T017, FR-001): the declarations of one enum name in one list make one enum with
//! the members of all of them. Only the first may leave its first member without a value (TS2432), and a `const` enum
//! merges with `const` ones alone (TS2567).

use std::collections::HashMap;

use rtc_swc::ast::{Decl, TsEnumDecl};
use rtc_swc::common::{BytePos, Spanned};

use crate::binder::Checker;
use crate::check_decl::Hoisted;

/// A declaration: its file and where its name starts.
type DeclKey = (usize, BytePos);

/// The enums declared more than once in a list.
#[derive(Clone, Debug, Default)]
pub(crate) struct EnumMerges {
    /// The declarations of each such enum, in order, by its first one.
    groups: HashMap<DeclKey, Vec<TsEnumDecl>>,
    /// The first declaration of each later one.
    first_of: HashMap<DeclKey, DeclKey>,
}

impl Checker {
    /// Records the enums of a list that are declared more than once.
    pub(crate) fn group_enums(&mut self, items: &[Hoisted<'_>]) {
        let mut groups: Vec<Vec<&TsEnumDecl>> = Vec::new();
        for item in items {
            let Hoisted::Decl(Decl::TsEnum(decl)) = item else { continue };
            match groups.iter_mut().find(|g| g[0].id.sym == decl.id.sym) {
                Some(group) => group.push(decl),
                None => groups.push(vec![decl]),
            }
        }
        for group in groups.into_iter().filter(|g| g.len() > 1) {
            let first = (self.file, group[0].id.span.lo);
            for later in &group[1..] {
                self.declared.enum_merges.first_of.insert((self.file, later.id.span.lo), first);
            }
            self.declared.enum_merges.groups.insert(first, group.into_iter().cloned().collect());
        }
    }

    /// Whether `decl` repeats an enum declared before it in its list.
    pub(crate) fn is_later_enum(&self, decl: &TsEnumDecl) -> bool {
        self.declared.enum_merges.first_of.contains_key(&(self.file, decl.id.span.lo))
    }

    /// The declarations `decl` is merged with, itself included, in order.
    pub(crate) fn enum_group(&self, decl: &TsEnumDecl) -> Vec<TsEnumDecl> {
        let key = (self.file, decl.id.span.lo);
        let first = self.declared.enum_merges.first_of.get(&key).copied().unwrap_or(key);
        self.declared.enum_merges.groups.get(&first).cloned().unwrap_or_else(|| vec![decl.clone()])
    }

    /// The errors of an enum declared more than once, given at its first declaration: TS2567 at each name when some
    /// are `const` and others are not, and TS2432 at the first member of a later declaration without a value when an
    /// earlier one has none either.
    pub(crate) fn check_merged_enum(&mut self, decl: &TsEnumDecl) {
        let group = self.enum_group(decl);
        if group.len() < 2 || self.is_later_enum(decl) {
            return;
        }
        if group.iter().any(|d| d.is_const != group[0].is_const) {
            for declaration in &group {
                let message = crate::merging::ENUM_CONFLICT.to_owned();
                self.report_official(2567, declaration.id.span, message);
            }
            return;
        }
        let open = group.iter().filter_map(|d| d.members.first()).filter(|first| first.init.is_none());
        for member in open.skip(1).map(|m| m.id.span()).collect::<Vec<_>>() {
            let message = "In an enum with multiple declarations, only one declaration can omit an initializer for its first enum element.";
            self.report_official(2432, member, message.to_owned());
        }
    }
}
