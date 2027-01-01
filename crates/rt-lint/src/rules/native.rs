//! `lint::blocking-call`: a function of a C library that stops the thread, declared without `@blocking`.

use rtc_diag::{Code, Diagnostic};
use rtc_swc::ast::{Decl, ModuleDecl, ModuleItem, Stmt, TsEntityName, TsModuleName, TsNamespaceBody, TsType};
use rtc_swc::common::Spanned;

use crate::module::Module;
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

/// Whether a function gives its value at once. The module that rt writes for a C library gives a promise for one with
/// `@blocking`.
fn stops(module: &Module<'_>, from: &str, name: &str) -> bool {
    let declared = module.file.imports.get(from).and_then(|file| module.program.module(*file));
    let Some(declared) = declared else { return false };
    let inside = declared.ast.body.iter().filter_map(|item| match item {
        ModuleItem::Stmt(Stmt::Decl(Decl::TsModule(declared))) => match (&declared.id, &declared.body) {
            (TsModuleName::Str(id), Some(TsNamespaceBody::TsModuleBlock(block))) if str_text(id) == from => {
                Some(&block.body)
            }
            _ => None,
        },
        _ => None,
    });
    declared.ast.body.iter().chain(inside.flatten()).any(|item| is_at_once(item, name))
}

fn is_at_once(item: &ModuleItem, name: &str) -> bool {
    let ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) = item else { return false };
    let Decl::Fn(function) = &export.decl else { return false };
    let result = function.function.return_type.as_ref().map(|result| result.type_ann.as_ref());
    let is_promise = matches!(result, Some(TsType::TsTypeRef(given))
        if matches!(&given.type_name, TsEntityName::Ident(ident) if &*ident.sym == "Promise"));
    &*function.ident.sym == name && !is_promise
}
