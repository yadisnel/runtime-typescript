//! `lint::blocking-call`: a function of a C library that stops the thread, declared without `@blocking` (060).

use rtc_diag::{Code, Diagnostic};
use rtc_swc::ast::{Decl, ModuleDecl, ModuleItem, TsModuleName, TsNamespaceBody};
use rtc_swc::common::Spanned;
use rtc_syntax::parse::{Comment, FileKind, parse_file};

use crate::module::{Module, bounds};
use crate::names::str_text;
use crate::rules::library::calls;

/// The functions of the C library that wait: for time, for a disk, for the network, for another process or for a lock.
const WAITING: [&str; 46] = [
    "accept",
    "accept4",
    "clock_nanosleep",
    "connect",
    "epoll_wait",
    "fdatasync",
    "flock",
    "fread",
    "fsync",
    "fwrite",
    "getaddrinfo",
    "getchar",
    "gethostbyaddr",
    "gethostbyname",
    "getline",
    "getnameinfo",
    "lockf",
    "msgrcv",
    "msgsnd",
    "nanosleep",
    "pause",
    "pclose",
    "poll",
    "popen",
    "ppoll",
    "pread",
    "pselect",
    "pthread_cond_wait",
    "pthread_join",
    "pthread_mutex_lock",
    "pwrite",
    "read",
    "recv",
    "recvfrom",
    "recvmsg",
    "select",
    "sem_wait",
    "send",
    "sigwait",
    "sleep",
    "sync",
    "system",
    "usleep",
    "wait",
    "waitpid",
    "write",
];

/// The calls that stop the core.
pub fn check(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    for (_, callee) in calls(module) {
        let Some((from, name)) = module.imported(callee) else { continue };
        if from.starts_with("c:") && WAITING.contains(&name.as_str()) && stops(module, from, &name) {
            let message = format!("`{name}` stops the core and every request on it");
            out.push(module.finding(Code::LintBlockingCall, message, callee.span(), "it waits on the thread"));
        }
    }
}

/// Whether the declaration of a function lacks `@blocking`; no when the declaration is not found.
fn stops(module: &Module<'_>, from: &str, name: &str) -> bool {
    let Some(file) = module.file.imports.get(from) else { return false };
    let (Some(declarations), Some(text)) = (module.program.module(*file), module.texts.get(file)) else { return false };
    let comments = parse_file(text.as_bytes(), FileKind::Dts).comments;
    let bodies = declarations.ast.body.iter().filter_map(|item| match item {
        ModuleItem::Stmt(rtc_swc::ast::Stmt::Decl(Decl::TsModule(declared))) => match (&declared.id, &declared.body) {
            (TsModuleName::Str(id), Some(TsNamespaceBody::TsModuleBlock(block))) if str_text(id) == from => {
                Some(&block.body)
            }
            _ => None,
        },
        _ => None,
    });
    bodies.flatten().any(|item| is_function(item, name) && !is_marked(text, &comments, bounds(item).0))
}

fn is_function(item: &ModuleItem, name: &str) -> bool {
    matches!(item, ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export))
        if matches!(&export.decl, Decl::Fn(function) if &*function.ident.sym == name))
}

/// Whether the comment just before `start` has the mark.
fn is_marked(text: &str, comments: &[Comment], start: u32) -> bool {
    let before = comments.iter().rev().find(|comment| comment.end <= start);
    before.is_some_and(|comment| {
        text[comment.end as usize..start as usize].trim().is_empty() && comment.text.contains("@blocking")
    })
}
