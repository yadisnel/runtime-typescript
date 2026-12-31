//! The time zones that a program can name: the executable has those alone when every zone is a text that is
//! known when the program is checked. `time::unknown-zone` is one of those texts that the database does not have.

use std::collections::BTreeSet;

use rt_tz::Zone;
use rtc_analysis::templates::known_text;
use rtc_diag::Code;
use rtc_swc::ast::{BinaryOp, CallExpr, Callee, Expr, ExprOrSpread, MemberExpr, MemberProp, OptChainBase};
use rtc_swc::common::Spanned;
use rtc_syntax::walk::{Visit, walk_expr, walk_module};
use rtc_types::Checked;
use rtc_types::intern::{Type, TypeId};

use crate::schedules::{self, Timezone};
use crate::text_names::{Misfit, Names};
use crate::validated_types;

/// The folder of the module: the name that a program imports is an export of `mod.ts`.
const MODULE: &str = "rt:time/";
/// The folders whose own use of the zones is of no interest: they take them from the program.
const LIBRARY: [&str; 2] = [MODULE, schedules::JOBS];
/// The static methods that take a zone or that may give any.
const STATIC: [(&str, &str); 6] = [
    ("PlainDate", "today"),
    ("TimeZone", "ids"),
    ("TimeZone", "of"),
    ("TimeZone", "system"),
    ("ZonedDateTime", "now"),
    ("ZonedDateTime", PARSE),
];
/// The one whose text has the zone in brackets.
const PARSE: &str = "parse";
/// The methods of an object that take a zone.
const OWN: [&str; 2] = ["toZoned", "withZone"];

/// The zones that the program names, or nothing when it may use any.
#[must_use]
pub fn named(checked: &Checked) -> Option<BTreeSet<String>> {
    let found = search(checked);
    (!found.is_any && !validated_types::reads_zones(checked)).then_some(found.names)
}

/// The zones that the project names and the database does not have, in the order of the program.
pub(crate) fn misfits(checked: &Checked) -> Vec<Misfit> {
    search(checked).misfits
}

#[derive(Default)]
struct Found {
    names: BTreeSet<String>,
    is_any: bool,
    misfits: Vec<Misfit>,
}

fn search(checked: &Checked) -> Found {
    let program = &checked.program;
    let mut found = Found::default();
    for module in program.modules.iter().filter(|module| !LIBRARY.iter().any(|folder| module.name.starts_with(folder)))
    {
        let is_own = !module.name.starts_with("rt:");
        let mut finder = Finder { names: Names { program, file: module.file }, is_own, found: &mut found };
        walk_module(&mut finder, &module.ast);
    }
    found
}

struct Finder<'p, 'f> {
    names: Names<'p>,
    /// Whether the module is of the project.
    is_own: bool,
    found: &'f mut Found,
}

impl<'a> Visit<'a> for Finder<'_, '_> {
    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Call(call) if self.schedule(call) || self.call(call) => {}
            _ if schedules::is_schedule(self.names, expr) => self.found.is_any = true,
            Expr::Member(member) => self.member(member, expr),
            Expr::OptChain(chain) => {
                if let OptChainBase::Member(member) = &*chain.base {
                    self.found.is_any |= self.is_method(member).is_some();
                }
                walk_expr(self, expr);
            }
            // The class is not called.
            Expr::Bin(test) if test.op == BinaryOp::InstanceOf => {
                self.expr(&test.left);
                if self.time_class(&test.right).is_none() {
                    self.expr(&test.right);
                }
            }
            Expr::Ident(_) if self.is_whole(expr) => self.found.is_any = true,
            _ => walk_expr(self, expr),
        }
    }
}

impl Finder<'_, '_> {
    /// Reads the zone of a call of `schedule`; `false` for another one.
    fn schedule(&mut self, call: &CallExpr) -> bool {
        if !schedules::is_call(self.names, call) {
            return false;
        }
        match schedules::timezone(call) {
            Timezone::Usual => {}
            Timezone::Written(zone) => self.zone(zone, false, true),
            Timezone::Unknown => self.found.is_any = true,
        }
        for argument in &call.args {
            self.expr(&argument.expr);
        }
        true
    }

    /// Reads the call of a method that takes a zone; `false` for another one.
    fn call(&mut self, call: &CallExpr) -> bool {
        let Callee::Expr(callee) = &call.callee else { return false };
        let Expr::Member(member) = &**callee else { return false };
        let Some(name) = self.written(member) else { return false };
        if let Some(class) = self.time_class(&member.obj) {
            if STATIC.contains(&(class, name.as_str())) {
                self.argument(call.args.first(), name == PARSE, true);
            }
        } else {
            let Some(is_known) = self.is_method(member).filter(|_| OWN.contains(&name.as_str())) else { return false };
            self.argument(call.args.first(), false, is_known);
            self.expr(&member.obj);
        }
        for argument in &call.args {
            self.expr(&argument.expr);
        }
        true
    }

    /// The use of a member that is not a call of it.
    fn member(&mut self, member: &MemberExpr, whole: &Expr) {
        let name = self.written(member);
        if let Some(class) = self.time_class(&member.obj) {
            self.found.is_any |= name.is_none_or(|name| STATIC.contains(&(class, name.as_str())));
        } else if self.time_class(whole).is_some() {
            self.found.is_any = true;
        } else if !self.is_module(&member.obj) || name.is_none() {
            self.found.is_any |= self.is_method(member).is_some();
            walk_expr(self, whole);
        }
    }

    /// Reads the zone of `argument`, or the text that has it in brackets. `is_known` says that a zone is what the method
    /// called takes.
    fn argument(&mut self, argument: Option<&ExprOrSpread>, in_brackets: bool, is_known: bool) {
        match argument.filter(|argument| argument.spread.is_none()) {
            Some(argument) => self.zone(&argument.expr, in_brackets, is_known),
            None => self.found.is_any = true,
        }
    }

    /// The same for an argument that is there.
    fn zone(&mut self, written: &Expr, in_brackets: bool, is_known: bool) {
        let Some(texts) = self.texts(written) else {
            self.found.is_any = true;
            return;
        };
        for text in texts {
            let Some(name) = (if in_brackets { bracketed(&text) } else { Some(text.as_str()) }) else { continue };
            if let Some(zone) = Zone::in_any_case(name) {
                self.found.names.insert(zone.name().to_owned());
            } else if is_known && self.is_own {
                let message = format!("`{name}` is not a time zone of the IANA database");
                let at = Misfit::at(Code::TimeUnknownZone, self.names.file, written.span());
                self.found.misfits.push(Misfit { message, ..at });
            }
        }
    }

    /// The texts that `expr` may be, without those of a `TimeZone`, which came from another call. Nothing when they are not
    /// known.
    fn texts(&self, expr: &Expr) -> Option<Vec<String>> {
        let Names { program, file } = self.names;
        if let Some(text) = known_text(program, file, expr) {
            return Some(vec![text]);
        }
        let mut texts = Vec::new();
        for member in program.types.members(program.type_of(file, expr)?) {
            match program.types.get(member) {
                Type::StringLiteral(text) => texts.push(text.clone()),
                _ if self.is_of_module(member) => {}
                _ => return None,
            }
        }
        Some(texts)
    }

    /// Whether the object of `member`, one of [`OWN`], is known to be of `rt:time`: one of an interface with the method
    /// may be. Nothing for another member.
    fn is_method(&self, member: &MemberExpr) -> Option<bool> {
        let Names { program, file } = self.names;
        let ty = program.type_of(file, &member.obj);
        match self.written(member) {
            Some(name) => OWN.contains(&name.as_str()).then(|| ty.is_some_and(|ty| self.is_of_module(ty))),
            None => program.types.members(ty?).iter().any(|ty| self.is_of_module(*ty)).then_some(false),
        }
    }

    fn is_of_module(&self, ty: TypeId) -> bool {
        let program = self.names.program;
        program.classes.iter().any(|class| class.instance == ty && self.is_inside(class.file))
    }

    /// Whether `file` is one of the module.
    fn is_inside(&self, file: usize) -> bool {
        self.names.program.module(file).is_some_and(|module| module.name.starts_with(MODULE))
    }

    /// The class of `rt:time` with one of the methods of [`STATIC`] that `expr` names.
    fn time_class(&self, expr: &Expr) -> Option<&'static str> {
        let symbol = &self.names.program.symbols[self.names.named(expr)?];
        let name = self.is_inside(symbol.file).then_some(&symbol.name)?;
        STATIC.iter().map(|(class, _)| *class).find(|class| class == name)
    }

    /// Whether `expr` is the module, as `import * as` names it.
    fn is_module(&self, expr: &Expr) -> bool {
        let Names { program, .. } = self.names;
        let module = self.names.named(expr).and_then(|symbol| program.symbols[symbol].namespace);
        module.is_some_and(|file| self.is_inside(file))
    }

    /// Whether `expr` is a class or the module as a value, with which a program can do anything.
    fn is_whole(&self, expr: &Expr) -> bool {
        self.time_class(expr).is_some() || self.is_module(expr)
    }

    /// The name of a member, when it is known.
    fn written(&self, member: &MemberExpr) -> Option<String> {
        match &member.prop {
            MemberProp::Ident(name) => Some(name.sym.to_string()),
            MemberProp::Computed(name) => known_text(self.names.program, self.names.file, &name.expr),
            MemberProp::PrivateName(name) => Some(format!("#{}", name.name)),
        }
    }
}

/// The zone in the first brackets of a text of RFC 9557.
fn bracketed(text: &str) -> Option<&str> {
    let (_, rest) = text.split_once('[')?;
    let (name, _) = rest.split_once(']')?;
    Some(name.strip_prefix('!').unwrap_or(name))
}
