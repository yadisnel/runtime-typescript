//! rt's type checker: it checks the programs of the subset as the official TypeScript compiler does and
//! reports each type error with a code of [`codes`], at the span the official compiler reports.
//!
//! The checker is a library without I/O: the driver hands it the text of each module.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, HashMap};

use rtc_syntax::imports::{ImportKind, imports};
use rtc_syntax::parse::{FileKind, parse_file};

pub use application::{APPLICATION, HANDLE, Origin, Router, wrong_parameter};
pub use enum_constants::{is_number_name, number_text};
pub use functions::{ANSWERS, FUNCTIONS};
pub use lang::{text_of, written_text};
pub use lang_classes::interfaces as library_interfaces;
use library::ERRORS;
pub use library::web_names;
use links::Links;
pub use rt_fast_hash as fast_hash;
pub use rtc_syntax::walk;
pub use shown_texts::quoted;
pub use strict_calls::SCRIPT;
use tagged::TEMPLATE_TEXTS;
pub use web_standards::web_global;
pub use wire::{WireForm, WireMember, WirePart};

mod abstract_reads;
mod accessibility;
mod accessor_signatures;
mod alias_cycles;
mod aliases;
mod ambient;
mod annex_b;
mod any_lost;
mod any_use;
mod application;
mod arithmetic;
mod arities;
mod array_interfaces;
mod array_joins;
mod array_lengths;
mod assign_patterns;
mod assigned;
mod attempts;
mod big_literals;
mod binder;
mod bound_callbacks;
mod build_results;
mod builtins;
mod candidates;
mod check_decl;
mod check_expr;
mod circular;
mod class_check;
mod class_overloads;
mod class_reads;
mod class_values;
mod classes;
pub mod codes;
mod comments;
mod comparable;
mod complexity;
mod computed_names;
mod conditional_types;
mod const_arguments;
mod constant_parts;
mod constraint_cycles;
mod constructor_fields;
mod contexts;
mod control_flow;
pub mod declarations;
pub mod decorated;
mod decorators;
mod default_cycles;
mod default_specifiers;
mod deferred_aliases;
mod delegation;
pub mod describe;
mod detached;
mod discriminants;
mod early_inference;
mod elaborate;
mod enum_constants;
mod enum_merges;
mod enum_objects;
mod enums;
mod environment;
mod equalities;
mod evolving_arrays;
mod exits;
mod expando;
mod field_cycles;
mod field_types;
mod field_values;
mod flow;
mod function_members;
mod function_objects;
mod function_properties;
mod functions;
mod generic_members;
mod generic_reads;
mod generic_values;
mod generics;
mod given_parameters;
mod global_object;
mod global_values;
mod grammar;
mod hashable;
mod heritage;
mod hrefs;
mod import_types;
mod imports;
mod index_errors;
mod indexed_types;
mod infer;
mod inferred_members;
mod inferred_results;
mod inherited_members;
mod instance_tests;
mod instantiated_queries;
pub mod intern;
mod intersections;
pub mod ir;
mod joined_literals;
pub mod jsx;
pub mod jsx_calls;
pub mod jsx_html;
mod jsx_tree;
mod kept_values;
mod key_tests;
mod keys;
mod known_utilities;
mod lang;
mod lang_bases;
mod lang_classes;
mod lang_constants;
mod lang_generators;
mod lang_iterables;
pub mod lang_kinds;
mod lang_receivers;
mod lang_regexps;
mod lang_thenables;
mod lang_values;
mod last_assigned;
mod late;
mod late_returns;
mod later_parameters;
mod layers;
mod lazy_imports;
mod lib_types;
mod library;
mod library_classes;
mod links;
pub mod lists;
mod literal_accessors;
mod literal_candidates;
mod literal_freshness;
mod literal_indexes;
mod literal_keys;
mod literal_members;
mod loop_types;
mod mapped_inference;
mod mapped_relations;
mod mapped_templates;
mod mapped_types;
mod member_merges;
mod merging;
mod meta_properties;
mod method_writes;
mod missing_names;
mod module_aliases;
mod module_cycles;
mod module_values;
mod modules;
mod namespaces;
mod narrowed_reads;
mod narrowing;
mod native_values;
pub mod numeric;
mod objects;
mod open_classes;
mod open_lists;
mod operand_assignments;
mod optional_chains;
mod options;
mod order;
mod overload_fit;
mod overloads;
mod pattern_groups;
mod pattern_literals;
mod pattern_shapes;
mod patterns;
mod predicates;
mod private_names;
mod property_keys;
mod query_rows;
mod receivers;
mod recursive_returns;
mod regex_class;
mod regex_grammar;
pub mod relate;
mod repeated_functions;
mod sendable;
mod shown_texts;
mod signature;
mod spread_tuples;
mod spreads;
mod sql_check;
mod strict_calls;
mod strict_rules;
mod strict_this;
mod structure;
pub mod summary;
mod symbol_uses;
mod syntax_rules;
mod tagged;
mod target_places;
mod template_indexes;
mod text_templates;
mod thenables;
mod this_types;
mod truthiness;
mod tuple_relations;
mod tuple_rules;
pub mod tuples;
mod type_argument_counts;
mod type_env;
mod type_index_errors;
mod type_names;
mod type_ops;
mod type_order;
mod union_calls;
mod unions;
mod unknown_use;
mod untyped_loops;
mod untyped_reads;
mod unused_directives;
mod using;
mod utility_bounds;
mod utility_types;
mod variance;
mod waiting_places;
mod waiting_reader;
mod weak_types;
mod web_standards;
mod wire;

/// One module of the program: its name, as imports name it, and its text.
#[derive(Clone, Copy, Debug)]
pub struct File<'a> {
    /// The module's path, relative to the project's `src`.
    pub name: &'a str,
    /// The source text.
    pub text: &'a str,
}

/// A type error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// A code of [`codes::CODES`].
    pub code: &'static str,
    /// The index of the file in the list given to [`check`].
    pub file: usize,
    /// The byte offset of the error's start in its file.
    pub start: u32,
    /// The byte offset after its end.
    pub end: u32,
    /// What is wrong, in plain English.
    pub message: String,
    /// What the span shows, for the line under it; empty for type errors.
    pub label: String,
    /// The number the official compiler gives this error, for a `type::other` error; 0 otherwise, where the
    /// code's row of [`codes::CODES`] tells the numbers.
    pub official: u32,
}

/// What checking a program gives.
#[derive(Debug)]
pub struct Checked {
    /// The type errors, in the order of the files and, in a file, of their starts.
    pub diagnostics: Vec<Diagnostic>,
    /// The typed IR of the program (`contracts/typed-ir.md`).
    pub program: ir::Program,
    /// The same of the program without decorators, when it has them: what the passes of the compiler read.
    plain: Option<Box<ir::Program>>,
}

impl Checked {
    /// The program as the passes of the compiler read it: each call of a member of the language core is a call of its
    /// function in `std/lang/`, and each enum a constant. What shows the program to a person reads it as it was
    /// written, without this. A program with errors stays as it is.
    #[must_use]
    pub fn link(mut self) -> Self {
        if self.diagnostics.is_empty() {
            if let Some(plain) = self.plain.take() {
                self.program = plain.named_as(&self.program);
            }
            lang::link(&mut self.program);
        }
        self
    }
}

/// Checks the modules of a program. A file with a syntax error has no module to check; its syntax errors are
/// reported by `rtc-syntax`.
#[must_use]
pub fn check(files: &[File<'_>]) -> Checked {
    let modules: Vec<Option<rtc_swc::ast::Module>> = files.iter().map(parse).collect();
    check_parsed(files, modules)
}

/// A module the module graph has parsed, with the modules its imports lead to.
#[derive(Debug)]
pub struct Linked<'a> {
    /// Its name and its text.
    pub file: File<'a>,
    /// Its syntax tree; `None` with a syntax error.
    pub module: Option<rtc_swc::ast::Module>,
    /// The index in the program of the module each specifier leads to. The graph has reported those that are missing.
    pub imports: HashMap<String, usize>,
}

/// Checks a program the module graph has parsed and resolved. Its modules see the names that `environment`, the text of
/// a declaration file, declares, unless they declare them.
///
/// # Panics
///
/// When `environment` does not parse.
#[must_use]
pub fn check_linked(program: Vec<Linked<'_>>, environment: &str) -> Checked {
    check_routed(program, environment, None)
}

/// Checks a program as [`check_linked`] does, with the router of its files of `src/routes/`.
///
/// # Panics
///
/// When `environment` or the text of `router` does not parse.
#[must_use]
pub fn check_routed(program: Vec<Linked<'_>>, environment: &str, router: Option<&Router>) -> Checked {
    check_in_order(program, environment, router, (&QueryRows::new(), None))
}

/// The types of the rows that a database gives to the queries that write none, by the file and the first byte of each
/// one. A type of a module is `import("…").Name`, with a specifier of the imports of the file.
pub type QueryRows = HashMap<(usize, u32), String>;

/// The same as [`check_routed`] with the types of the rows of the queries, for a program whose modules run in `order`,
/// which is that of the module graph. It has the modules that the settings of the project bring too, which no text
/// imports.
///
/// # Panics
///
/// When `environment`, the text of `router` or a type of `rows` does not parse.
#[must_use]
pub fn check_queried(
    program: Vec<Linked<'_>>,
    environment: &str,
    router: Option<&Router>,
    rows: &QueryRows,
    order: Vec<usize>,
) -> Checked {
    check_in_order(program, environment, router, (rows, Some(order)))
}

fn check_in_order(
    program: Vec<Linked<'_>>,
    environment: &str,
    router: Option<&Router>,
    (rows, order): (&QueryRows, Option<Vec<usize>>),
) -> Checked {
    let files: Vec<File<'_>> = program.iter().map(|linked| linked.file).collect();
    let (modules, imports) = program.into_iter().map(|linked| (linked.module, linked.imports)).unzip();
    check_with_links(&files, modules, Links::Resolved(imports, order), (Some((environment, rows)), router))
}

/// The module of a file: a declaration file for a name ending in `.d.ts`, TSX for `.tsx`; `None` with a syntax error.
pub(crate) fn parse(file: &File<'_>) -> Option<rtc_swc::ast::Module> {
    parse_file(file.text.as_bytes(), kind_of(file)).program
}

pub(crate) fn kind_of(file: &File<'_>) -> FileKind {
    let tsx = std::path::Path::new(file.name).extension().is_some_and(|e| e.eq_ignore_ascii_case("tsx"));
    if file.name.ends_with(".d.ts") {
        FileKind::Dts
    } else if tsx || file.name == APPLICATION {
        // The router has the elements of the pages.
        FileKind::Tsx
    } else {
        FileKind::Ts
    }
}

/// The comments of the files `written` in the program that expect an error of `found` and have none.
fn unused_directives(written: &[File<'_>], found: &[Diagnostic]) -> Vec<Diagnostic> {
    let expecting = written.iter().enumerate().filter(|(_, file)| file.text.contains("@ts-expect-error"));
    expecting
        .flat_map(|(index, file)| {
            let comments = parse_file(file.text.as_bytes(), kind_of(file)).comments;
            unused_directives::check(index, file.text, &comments, found)
        })
        .collect()
}

/// Checks the modules of a program already parsed, one per file.
pub(crate) fn check_parsed(files: &[File<'_>], modules: Vec<Option<rtc_swc::ast::Module>>) -> Checked {
    let links = Links::of_names(files.iter().map(|file| file.name.replace('\\', "/")).collect());
    check_with_links(files, modules, links, (None, None))
}

/// Hoists and checks the modules, except those of `late`; each comes after those it imports. Those of the library end
/// before the first one of the program starts, so nothing that the program writes changes what they leave.
fn check_modules(checker: &mut binder::Checker, modules: &[Option<rtc_swc::ast::Module>], late: &[usize]) {
    // Hoisting first, dependencies before the modules that import them, so a module's imports are bound before
    // its signatures name what they import.
    checker.check_alias_cycles(modules);
    let mut hoisted = vec![false; modules.len()];
    let mut groups = module_cycles::hoisting_groups(&checker.links, modules);
    // Any module may name the error classes, which name nothing of theirs.
    if let Some(errors) = checker.declared.errors {
        groups.retain(|group| *group != [errors]);
        groups.insert(0, vec![errors]);
    }
    groups.retain(|group| !group.iter().any(|index| late.contains(index)));
    let (library, own) = module_cycles::library_first(checker, modules, groups);
    check_groups(checker, modules, &library, &mut hoisted);
    check_groups(checker, modules, &own, &mut hoisted);
}

fn check_groups(
    checker: &mut binder::Checker,
    modules: &[Option<rtc_swc::ast::Module>],
    groups: &[Vec<usize>],
    hoisted: &mut [bool],
) {
    for group in groups {
        checker.hoist_group(group, modules, hoisted);
    }
    let order: Vec<usize> = groups.concat();
    // Every import is bound before the first module is checked, and each module comes after those it imports.
    for pass in [binder::Checker::bind_other_imports, binder::Checker::check_module, binder::Checker::check_sent_values]
    {
        for index in order.iter().copied() {
            checker.enter_module(index);
            if let Some(module) = &modules[index] {
                pass(checker, module);
            }
            checker.leave_module();
        }
    }
}

/// Writes the module of the server functions, whose place is `late.functions`, and checks it and the application, which
/// calls it: the types of what the other modules export say what is in it.
fn check_functions<'t>(
    checker: &mut binder::Checker,
    files: &mut [File<'t>],
    modules: &mut [Option<rtc_swc::ast::Module>],
    between: functions::Between,
    text: &'t std::cell::OnceCell<String>,
) -> ir::ServerFunctions {
    let late = [between.file, between.caller];
    let functions = between.file;
    let mut all = functions::find(checker, files);
    let code = functions::code(checker, &all);
    let forms = functions::forms(checker, &mut all);
    let text = text.get_or_init(|| functions::text(files, &all, &code, between.is_of_tests));
    files[functions].text = text;
    checker.modules[functions].text.clone_from(text);
    modules[functions] = parse(&files[functions]);
    // Every other module is hoisted by now.
    let mut hoisted: Vec<bool> = (0..modules.len()).map(|index| !late.contains(&index)).collect();
    check_groups(checker, modules, &late.map(|index| vec![index]), &mut hoisted);
    ir::ServerFunctions { text: text.clone(), all, forms }
}

/// The module of `file`, with nothing known of it yet.
fn module_info(file: &File<'_>) -> modules::ModuleInfo {
    modules::ModuleInfo { name: file.name.replace('\\', "/"), text: file.text.to_owned(), ..Default::default() }
}

/// Adds to a program the modules that it may use and nobody writes: those of the language core and of the web standards,
/// the one of the application, which it gives, and the one of the error classes.
fn join_toolchain<'r>(
    checker: &mut binder::Checker,
    files: &mut Vec<File<'r>>,
    modules: &mut Vec<Option<rtc_swc::ast::Module>>,
    router: Option<&'r Router>,
) -> (Option<application::Application<'r>>, Option<functions::Between>) {
    let joining = lang::modules_for(files, router.is_some());
    let places = files.iter().chain(&joining).enumerate().map(|(at, file)| (file.name, at)).collect();
    for file in joining {
        checker.links.push(file.name, lang::imports(file.name, &places));
        modules.push(parse(&file));
        files.push(file);
    }
    // Only the module graph knows where each import of the application leads.
    let has_functions = functions::may_have(files) && !checker.links.reports_missing();
    let (file, place) = (files.len(), files.len() + usize::from(has_functions));
    let application = application::find(files, modules, place, router);
    let caller = application.map(|application| application.file);
    let host = functions::host(files, &checker.links).filter(|_| caller.is_none());
    let between = caller.or(host).filter(|_| has_functions);
    let between = between.map(|caller| functions::Between { file, caller, is_of_tests: host.is_some() });
    if between.is_some() {
        checker.links.push(FUNCTIONS, functions::imports(files));
        modules.push(None);
        files.push(File { name: FUNCTIONS, text: "" });
    }
    if let Some(between) = between.filter(|between| between.is_of_tests) {
        functions::go_between(&mut checker.links, between.caller, between.file);
    }
    if let Some(application) = application {
        let file = File { name: APPLICATION, text: application.text() };
        checker.links.push(APPLICATION, application.imports(files, between.map(|between| between.file)));
        modules.push(parse(&file));
        files.push(file);
    }
    if files.iter().any(|file| comments::is_in_code(file, |text| text.contains("Error"))) {
        checker.declared.errors = Some(files.len());
        checker.links.push(library::ERRORS_NAME, HashMap::new());
        files.push(File { name: library::ERRORS_NAME, text: ERRORS });
        modules.extend(files.last().map(parse));
    }
    (application, between)
}

/// Checks the modules of a program whose imports lead where `links` says, and again without its decorators when it has
/// them.
fn check_with_links(
    files: &[File<'_>],
    modules: Vec<Option<rtc_swc::ast::Module>>,
    links: Links,
    around: (Option<(&str, &QueryRows)>, Option<&Router>),
) -> Checked {
    let mut read = files.iter().zip(&modules).filter(|(file, _)| file.text.contains('@'));
    if !read.any(|(_, module)| module.as_ref().is_some_and(decorated::has_decorators)) {
        return check_texts(files, modules, links, around, true);
    }
    let mut checked = check_texts(files, modules, links.clone(), around, true);
    if !checked.diagnostics.is_empty() {
        return checked;
    }
    let texts: Vec<&str> = files.iter().map(|file| file.text).collect();
    let rewritten = decorated::rewrite(&mut checked.program, &texts);
    let mut plain = files.to_vec();
    for (index, file) in plain.iter_mut().enumerate() {
        file.text = rewritten.get(&index).map_or(file.text, |one| one.text.as_str());
    }
    let modules = plain.iter().map(parse).collect();
    let rows = around.0.map_or_else(QueryRows::new, |(_, rows)| moved(rows, &rewritten));
    let around = (around.0.map(|(environment, _)| (environment, &rows)), around.1);
    let mut again = check_texts(&plain, modules, links, around, false);
    if let Some(wrong) = again.diagnostics.first() {
        // The lowering names the decorators of a program that still has them, with this.
        checked.program.refused = Some(wrong.message.clone());
        return checked;
    }
    again.program.rewritten = rewritten;
    checked.plain = Some(Box::new(again.program));
    checked
}

/// `rows` with the place of each query in the texts of `rewritten`.
fn moved(rows: &QueryRows, rewritten: &BTreeMap<usize, decorated::Rewritten>) -> QueryRows {
    let place = |(file, start): (usize, u32)| {
        rewritten.get(&file).map_or(Some((file, start)), |text| text.after(start).map(|start| (file, start)))
    };
    rows.iter().filter_map(|(at, row)| Some((place(*at)?, row.clone()))).collect()
}

/// Leaves in `diagnostics` what the official compiler reports, in its order; `of_the_text` has the places of the errors of
/// the texts.
fn tidy(diagnostics: &mut Vec<Diagnostic>, of_the_text: &std::collections::HashSet<(usize, u32, u32)>) {
    diagnostics.sort_by_key(|d| (d.file, d.start, d.end));
    // A part checked twice (the elaboration of `satisfies`, a type literal read again) reports the same error once,
    // as the official compiler does; the order of the errors at one place stays that of the checks.
    let mut seen = std::collections::HashSet::new();
    diagnostics.retain(|d| seen.insert((d.file, d.start, d.end, d.code, d.message.clone())));
    // An error of the text of a module hides every other one, as in the official compiler.
    if !of_the_text.is_empty() {
        diagnostics.retain(|d| of_the_text.contains(&(d.file, d.start, d.official)));
    }
}

/// Checks the modules of a program, with the strict-mode rules if `is_strict`. The module of the error classes joins
/// those that may name one.
fn check_texts<'r>(
    files: &[File<'r>],
    mut modules: Vec<Option<rtc_swc::ast::Module>>,
    links: Links,
    (environment, router): (Option<(&str, &QueryRows)>, Option<&'r Router>),
    is_strict: bool,
) -> Checked {
    let mut checker = binder::Checker::new(0);
    checker.links = links;
    let text_of_functions = std::cell::OnceCell::new();
    let mut files = files.to_vec();
    let written = files.len();
    let (application, between) = join_toolchain(&mut checker, &mut files, &mut modules, router);
    checker.modules = files.iter().map(module_info).collect();
    if let Some((text, rows)) = environment {
        checker.declare_environment(text);
        checker.declare_query_rows(rows);
    }
    checker.record_value_types();
    let late = between.map(|between| [between.file, between.caller]);
    check_modules(&mut checker, &modules, late.as_ref().map_or(&[], |late| late));
    let functions = between.map(|own| check_functions(&mut checker, &mut files, &mut modules, own, &text_of_functions));
    checker.report_deferred_reads();
    checker.settle_elements();
    checker.settle_untyped_reads();
    let errors = checker.declared.errors;
    if errors.is_some_and(|errors| checker.modules.iter().all(|module| !module.imports.contains(&errors))) {
        modules.truncate(files.len() - 1);
    }
    let served = application.filter(|application| application.is_served(&mut checker));
    let mut diagnostics = std::mem::take(&mut checker.diagnostics);
    if let Some(served) = served {
        served.report(&mut diagnostics);
    } else if let Some(application) = application {
        modules[application.file] = None;
        if let Some([functions, _]) = late {
            modules[functions] = None;
        }
    }
    let callable = functions::callable(&mut checker, &files, functions.as_ref());
    let mut program = typed_ir(&mut checker, modules);
    program.callable = callable;
    (program.application, program.serves_in_code) = served.map_or((None, false), |served| served.called());
    program.router = router.map(|router| router.text.clone());
    program.functions = functions.filter(|_| served.is_some() || application.is_none());
    tidy(&mut diagnostics, &std::mem::take(&mut checker.declared.parse_errors));
    let unused = unused_directives(&files[..written], &diagnostics);
    diagnostics.extend(unused);
    // The strict-mode rules come after the type errors, for the parts that type-check.
    let texts: Vec<&str> = files.iter().map(|f| f.text).collect();
    if is_strict {
        let mut strict = strict_rules::check(&program, &texts, &diagnostics);
        any_use::keep_uses(&mut strict, &diagnostics, (&program, written), &checker.links);
        diagnostics.extend(strict);
    }
    diagnostics.retain(|d| d.file < written);
    close(&mut program, checker);
    Checked { diagnostics, program, plain: None }
}

/// Leaves `program` as the passes after `checker` read it.
fn close(program: &mut ir::Program, checker: binder::Checker) {
    let modules = program.take_modules();
    program.set_modules(modules);
    program.types.reader = waiting_reader::Reader::of(checker);
}

/// The typed IR of a checked program: the checker's symbols, types and tables, with the modules that parsed.
fn typed_ir(checker: &mut binder::Checker, modules: Vec<Option<rtc_swc::ast::Module>>) -> ir::Program {
    let parsed: Vec<ir::ModuleIr> = modules
        .into_iter()
        .enumerate()
        .filter_map(|(file, ast)| {
            let exports = checker.export_types(file);
            let export_symbols = checker.export_symbols(file);
            let exported_types = checker.types_of_exported_values(file);
            let info = &checker.modules[file];
            let run_imports = ast.as_ref().map(|ast| run_imports(&checker.links, file, ast)).unwrap_or_default();
            let loads = ast.as_ref().map(|ast| lazy_imports::loaded(&checker.links, file, ast)).unwrap_or_default();
            let runs_after = ast.as_ref().map(|ast| runs_after(checker, file, ast)).unwrap_or_default();
            ast.map(|ast| ir::ModuleIr {
                file,
                name: info.name.clone(),
                ast,
                imports: info.imports.clone(),
                run_imports,
                loads,
                runs_after,
                read: std::collections::BTreeSet::new(),
                exports,
                exported_types,
                export_symbols,
            })
        })
        .collect();
    let mut tables = std::mem::take(&mut checker.ir);
    // Many expressions have the same type.
    let mut known = HashMap::new();
    tables.map_types(&mut |ty| *known.entry(ty).or_insert_with(|| checker.without_this(ty)));
    let symbols = symbol_table(checker);
    let mut function_properties = checker.function_properties();
    for property in &mut function_properties {
        let opened = checker.opened(property.ty);
        property.ty = checker.without_this(opened);
    }
    let classes = checker.classes.iter().map(classes::ClassInfo::described).collect();
    let mut types = std::mem::take(&mut checker.types);
    types.open_array_interfaces();
    // The analysis, the lowering and the project copy the table.
    types.freeze();
    let instantiations = tables.take_instantiations();
    let given = checker.links.order().map(<[usize]>::to_vec);
    let template_texts = checker.library_scope_of(TEMPLATE_TEXTS).and_then(|scope| scope.type_of(TEMPLATE_TEXTS));
    let mut program = ir::Program::new(parsed, symbols, types, instantiations, classes, tables, given);
    program.template_texts = template_texts;
    program.enums = checker.enums();
    program.function_properties = function_properties;
    program.elements = std::mem::take(&mut checker.declared.elements.calls);
    program.library_generics = interfaces_of(checker, lang_classes::interfaces());
    program
}

/// The files that the module `file` imports for more than their types, in the order of its text, after those that its
/// elements call.
fn runs_after(checker: &binder::Checker, file: usize, ast: &rtc_swc::ast::Module) -> Vec<usize> {
    let written = imports(ast).into_iter().filter(|import| import.kind == ImportKind::Value);
    let written = written.filter_map(|import| checker.links.target(file, &import.specifier));
    checker.modules[file].needed.iter().copied().chain(written).collect()
}

/// The files that the module `file` imports without names.
fn run_imports(links: &Links, file: usize, ast: &rtc_swc::ast::Module) -> Vec<(rtc_swc::common::Span, usize)> {
    let sources = ast.body.iter().filter_map(|item| match item {
        rtc_swc::ast::ModuleItem::ModuleDecl(rtc_swc::ast::ModuleDecl::Import(import)) => {
            (import.specifiers.is_empty() && !import.type_only).then_some(&import.src)
        }
        _ => None,
    });
    sources.filter_map(|src| Some((src.span, links.target(file, &src.value.to_string_lossy())?))).collect()
}

/// The interner's index of the generic type of each interface of the library that `std/lang/` has a class for.
pub(crate) fn interfaces_of<'n>(
    checker: &binder::Checker,
    names: impl Iterator<Item = &'n str>,
) -> HashMap<String, u32> {
    let generics = names.filter_map(|name| {
        let scope = checker.library_scope_of(name)?;
        let generic = scope.generic_of(name).map(|(_, generic)| generic).or_else(|| {
            // An interface without parameters is an instance of a generic of its own.
            match checker.types.get(scope.type_of(name)?) {
                intern::Type::Instance { generic, .. } => Some(*generic),
                _ => None,
            }
        });
        Some((name.to_owned(), generic?))
    });
    generics.collect()
}

/// The symbols of a checked program.
fn symbol_table(checker: &mut binder::Checker) -> Vec<ir::SymbolInfo> {
    // What reads the program wants what a name of a class or of an interface stands for.
    let held = checker.held_types();
    let symbols = checker.symbols.iter().enumerate();
    let types: Vec<intern::TypeId> =
        symbols.map(|(index, symbol)| held.get(&index).copied().unwrap_or(symbol.ty)).collect();
    let types: Vec<intern::TypeId> = types
        .into_iter()
        .map(|ty| {
            let opened = checker.opened(ty);
            checker.without_this(opened)
        })
        .collect();
    let late: std::collections::HashSet<usize> = checker.declared.late_symbols.iter().cloned().flatten().collect();
    checker
        .symbols
        .iter()
        .enumerate()
        .map(|(index, symbol)| {
            let kind = match symbol.kind {
                _ if symbol.alias.is_some() => ir::SymbolKind::Import,
                binder::SymbolKind::Parameter => ir::SymbolKind::Parameter,
                _ if symbol.depth == 1 => ir::SymbolKind::ModuleBinding,
                _ => ir::SymbolKind::Local,
            };
            let ty = types[checker.declared_symbol(index)];
            ir::SymbolInfo {
                name: symbol.name.clone(),
                kind,
                file: symbol.file,
                // The symbol of a property read that is narrowed (`a.b`) is declared nowhere. One declared by checking a
                // declaration before its turn has another in its place.
                decl: if symbol.name.contains('.') || late.contains(&index) {
                    rtc_swc::common::DUMMY_SP
                } else {
                    symbol.decl
                },
                ty,
                declaring_type: None,
                target: symbol.alias,
                namespace: checker.declared.namespace_exports.get(&symbol.alias.unwrap_or(index)).copied(),
            }
        })
        .collect()
}
