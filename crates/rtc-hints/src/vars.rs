//! Which `var` declarations mean the same with `let` (016 `contracts/rewrites.md`).

use std::ops::Range;

use rtc_swc::ast::{
    ArrowFunctionBody, Class, ClassMember, Constructor, Decl, Expr, ForHead, Function, Module, ObjectPatProp, Pat,
    Stmt, VarDecl, VarDeclKind, VarDeclOrExpr,
};
use rtc_syntax::walk::{
    Visit, walk_class, walk_constructor, walk_decl, walk_expr, walk_function, walk_module, walk_stmt,
};

use crate::rewrites::range;

/// The starts of the `var` declarations of a module that can be `let`; `text` is its text without comments.
pub(crate) fn movable(module: &Module, text: &[u8]) -> Vec<u32> {
    let mut places = Places::default();
    walk_module(&mut places, module);
    let whole = 0..u32::try_from(text.len()).unwrap_or(u32::MAX);
    let vars: Vec<Var> = places.vars.iter().map(|found| places.var(found, &whole)).collect();
    let free = |var: &&Var| places.is_free(var, &vars, text);
    vars.iter().filter(free).map(|var| var.start).collect()
}

/// A `var` as the walk finds it.
struct Found {
    start: u32,
    names: Vec<String>,
    /// Whether each name has a value from the start.
    first_value: bool,
}

/// A `var` with the places that decide what it means.
struct Var {
    start: u32,
    names: Vec<String>,
    first_value: bool,
    /// The function it belongs to, or the module.
    function: Range<u32>,
    /// From the declaration to the end of its block: where a `let` is seen.
    seen: Range<u32>,
    /// Whether a loop of its function repeats it.
    repeated: bool,
}

/// The places of a module that decide what a `var` means.
#[derive(Default)]
struct Places {
    vars: Vec<Found>,
    functions: Vec<Range<u32>>,
    blocks: Vec<Range<u32>>,
    loops: Vec<Range<u32>>,
    /// The declarations that are the whole body of an `if` or of a loop, where `let` is not allowed.
    bare: Vec<u32>,
}

/// The smallest of `places` around `at`.
fn around(places: &[Range<u32>], at: u32) -> Option<&Range<u32>> {
    places.iter().filter(|place| place.contains(&at)).min_by_key(|place| place.end - place.start)
}

fn within(inner: &Range<u32>, outer: &Range<u32>) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

impl Places {
    fn var(&self, found: &Found, whole: &Range<u32>) -> Var {
        let function = around(&self.functions, found.start).unwrap_or(whole);
        let block = around(&self.blocks, found.start).filter(|block| within(block, function)).unwrap_or(function);
        let repeated = around(&self.loops, found.start).is_some_and(|looping| within(looping, function));
        Var {
            start: found.start,
            names: found.names.clone(),
            first_value: found.first_value,
            function: function.clone(),
            seen: found.start..block.end,
            repeated,
        }
    }

    fn is_free(&self, var: &Var, all: &[Var], text: &[u8]) -> bool {
        if self.bare.contains(&var.start) || (var.repeated && !var.first_value) {
            return false;
        }
        var.names.iter().all(|name| {
            let others: Vec<&Var> = all
                .iter()
                .filter(|other| {
                    other.start != var.start && other.function == var.function && other.names.contains(name)
                })
                .collect();
            let apart = |other: &&Var| {
                var.first_value
                    && other.first_value
                    && (other.seen.end <= var.seen.start || var.seen.end <= other.seen.start)
            };
            let captured = |at: u32| {
                self.functions.iter().any(|function| function.contains(&at) && !function.contains(&var.start))
            };
            others.iter().all(apart)
                && uses(name, text, &var.function).into_iter().all(|at| {
                    if var.seen.contains(&at) {
                        !(var.repeated && captured(at))
                    } else {
                        others.iter().any(|other| other.seen.contains(&at))
                    }
                })
        })
    }

    fn declared(&mut self, var: &VarDecl, in_head: bool) {
        if var.kind != VarDeclKind::Var {
            return;
        }
        let mut names = Vec::new();
        var.decls.iter().for_each(|d| names_of(&d.name, &mut names));
        let first_value = in_head || var.decls.iter().all(|d| d.init.is_some());
        self.vars.push(Found { start: range(var).start, names, first_value });
    }

    /// A statement that is not in a block.
    fn alone(&mut self, body: &Stmt) {
        if let Stmt::Decl(Decl::Var(var)) = body {
            self.bare.push(range(var.as_ref()).start);
        }
    }

    fn head(&mut self, head: &ForHead) {
        if let ForHead::VarDecl(var) = head {
            self.declared(var, true);
        }
    }

    /// A loop: the block of its head, and what it repeats.
    fn looping(&mut self, stmt: &Stmt, body: &Stmt) {
        self.blocks.push(range(stmt));
        self.loops.push(range(stmt));
        self.alone(body);
    }
}

/// Where a name is written in a part of the text, but not after a dot.
fn uses(name: &str, text: &[u8], part: &Range<u32>) -> Vec<u32> {
    let letter = |byte: &u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$') || !byte.is_ascii();
    let code = &text[part.start as usize..part.end as usize];
    let whole = |at: &usize| {
        let (before, after) = (&code[..*at], &code[at + name.len()..]);
        let is_member = before.trim_ascii_end().ends_with(b".") && !before.trim_ascii_end().ends_with(b"...");
        !before.last().is_some_and(letter) && !after.first().is_some_and(letter) && !is_member
    };
    let found = code.windows(name.len()).enumerate().filter(|(_, w)| *w == name.as_bytes()).map(|(at, _)| at);
    found.filter(whole).filter_map(|at| Some(part.start + u32::try_from(at).ok()?)).collect()
}

/// The names a pattern declares.
fn names_of(pat: &Pat, out: &mut Vec<String>) {
    match pat {
        Pat::Ident(name) => out.push(name.id.sym.to_string()),
        Pat::Array(array) => array.elems.iter().flatten().for_each(|p| names_of(p, out)),
        Pat::Rest(rest) => names_of(&rest.arg, out),
        Pat::Assign(assign) => names_of(&assign.left, out),
        Pat::Object(object) => object.props.iter().for_each(|prop| match prop {
            ObjectPatProp::KeyValue(pair) => names_of(&pair.value, out),
            ObjectPatProp::Assign(assign) => out.push(assign.key.id.sym.to_string()),
            ObjectPatProp::Rest(rest) => names_of(&rest.arg, out),
        }),
        Pat::Expr(_) | Pat::Invalid(_) => {}
    }
}

impl<'a> Visit<'a> for Places {
    fn stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Block(block) => self.blocks.push(range(block)),
            Stmt::Try(attempt) => {
                self.blocks.push(range(&attempt.block));
                self.blocks.extend(attempt.handler.iter().map(range));
                self.blocks.extend(attempt.finalizer.iter().map(range));
            }
            Stmt::Switch(switch) => self.blocks.extend(switch.cases.iter().map(range)),
            Stmt::If(branch) => {
                self.alone(&branch.cons);
                branch.alt.iter().for_each(|alt| self.alone(alt));
            }
            Stmt::Labeled(labeled) => self.alone(&labeled.body),
            Stmt::With(with) => self.alone(&with.body),
            Stmt::While(looping) => self.looping(stmt, &looping.body),
            Stmt::DoWhile(looping) => self.looping(stmt, &looping.body),
            Stmt::For(looping) => {
                self.looping(stmt, &looping.body);
                if let Some(VarDeclOrExpr::VarDecl(var)) = &looping.init {
                    self.declared(var, false);
                }
            }
            Stmt::ForOf(looping) => {
                self.looping(stmt, &looping.body);
                self.head(&looping.left);
            }
            Stmt::ForIn(looping) => {
                self.looping(stmt, &looping.body);
                self.head(&looping.left);
            }
            _ => {}
        }
        walk_stmt(self, stmt);
    }

    fn decl(&mut self, decl: &'a Decl) {
        if let Decl::Var(var) = decl {
            self.declared(var, false);
        }
        walk_decl(self, decl);
    }

    fn function(&mut self, function: &'a Function) {
        self.functions.push(range(function));
        walk_function(self, function);
    }

    fn constructor(&mut self, constructor: &'a Constructor) {
        self.functions.push(range(constructor));
        walk_constructor(self, constructor);
    }

    fn class(&mut self, class: &'a Class) {
        let blocks = class.body.iter().filter_map(|member| match member {
            ClassMember::StaticBlock(block) => Some(range(block)),
            _ => None,
        });
        self.functions.extend(blocks);
        walk_class(self, class);
    }

    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Arrow(arrow) = expr {
            self.functions.push(range(arrow));
            if let ArrowFunctionBody::FunctionBody(body) = arrow.body.as_ref() {
                self.blocks.push(range(body));
            }
        }
        walk_expr(self, expr);
    }
}
