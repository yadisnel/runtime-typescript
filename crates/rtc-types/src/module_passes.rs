//! The passes of the check over the modules: the ones of the library go through all of them before the first one of the
//! program, so nothing that the program writes changes what they leave.

use rtc_swc::ast::Module;

use crate::QueryRows;
use crate::binder::Checker;
use crate::kept_library::Library;
use crate::module_cycles::{hoisting_groups, library_first};

/// Hoists and checks the modules, except those of `late`; each comes after those it imports. What another check of the same
/// library left in `kept` is taken, and then only the other modules are checked. The queries of the program have `rows`.
pub(crate) fn check(
    checker: &mut Checker,
    modules: &[Option<Module>],
    late: &[usize],
    (kept, rows): (Option<&Library>, Option<&QueryRows>),
) {
    let mut groups = hoisting_groups(&checker.links, modules);
    groups.retain(|group| !group.iter().any(|index| late.contains(index)));
    let (mut library, own) = library_first(checker, modules, groups);
    // Any module may name the error classes, which name nothing of theirs.
    if let Some(errors) = checker.declared.errors {
        library.retain(|group| *group != [errors]);
        library.insert(0, vec![errors]);
    }
    let mut hoisted = vec![false; modules.len()];
    if kept.is_some_and(|kept| kept.leaves(checker, &library)) {
        library.iter().flatten().for_each(|index| hoisted[*index] = true);
    } else {
        let of_library = library.concat();
        checker.check_alias_cycles(modules, |index| of_library.contains(&index));
        check_groups(checker, modules, &library, &mut hoisted);
        if let Some(kept) = kept {
            kept.keep(checker, library);
        }
    }
    if let Some(rows) = rows {
        checker.declare_query_rows(rows);
    }
    checker.check_alias_cycles(modules, |_| true);
    check_groups(checker, modules, &own, &mut hoisted);
}

/// Hoists the modules of `groups` first, dependencies before the modules that import them, so the imports of a module are
/// bound before its signatures name what they import, and then checks them.
pub(crate) fn check_groups(
    checker: &mut Checker,
    modules: &[Option<Module>],
    groups: &[Vec<usize>],
    hoisted: &mut [bool],
) {
    for group in groups {
        checker.hoist_group(group, modules, hoisted);
    }
    let order: Vec<usize> = groups.concat();
    // Every import is bound before the first module is checked, and each module comes after those it imports.
    for pass in [Checker::bind_other_imports, Checker::check_module, Checker::check_sent_values] {
        for index in order.iter().copied() {
            checker.enter_module(index);
            if let Some(module) = &modules[index] {
                pass(checker, module);
            }
            checker.leave_module();
        }
    }
}
