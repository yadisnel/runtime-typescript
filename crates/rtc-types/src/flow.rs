//! Control-flow narrowing (007 T007, FR-003): a condition narrows the names it tests in the code it guards, as the
//! official compiler narrows them: truthiness, `!`, `&&`, `||`, `typeof x === "…"`, and equality with `undefined`,
//! `null` or a literal. An assignment narrows a name to the type assigned.

use std::collections::HashMap;

use rtc_swc::ast::{BinaryOp, Expr, Lit, UnaryOp};

use crate::binder::Checker;
use crate::intern::{Type, TypeId, well_known};

/// What a condition tells about one name: its symbol and its type where the condition has the value it was asked for.
pub(crate) type Fact = (usize, TypeId);

impl Checker {
    /// Opens a frame of narrowed types holding `facts`.
    pub fn push_facts(&mut self, facts: Vec<Fact>) {
        self.narrowing.push(facts.into_iter().collect());
    }

    /// Closes the innermost frame of narrowed types.
    pub fn pop_facts(&mut self) {
        self.narrowing.pop();
    }

    /// Narrows `symbol` to `ty` in the innermost frame.
    pub fn narrow_to(&mut self, symbol: usize, ty: TypeId) {
        if let Some(frame) = self.narrowing.last_mut() {
            frame.insert(symbol, ty);
        }
    }

    /// The type `symbol` is narrowed to at this point, innermost frame first.
    pub fn narrowed(&self, symbol: usize) -> Option<TypeId> {
        self.narrowing.iter().rev().find_map(|frame: &HashMap<usize, TypeId>| frame.get(&symbol).copied())
    }

    /// What `test` tells when it is `truthy` (or falsy).
    pub fn facts(&mut self, test: &Expr, truthy: bool) -> Vec<Fact> {
        match test {
            Expr::Paren(paren) => self.facts(&paren.expr, truthy),
            Expr::Unary(unary) if unary.op == UnaryOp::Bang => self.facts(&unary.arg, !truthy),
            Expr::Bin(binary) => match binary.op {
                BinaryOp::LogicalAnd if truthy => self.both(&binary.left, &binary.right, true),
                BinaryOp::LogicalOr if !truthy => self.both(&binary.left, &binary.right, false),
                BinaryOp::EqEqEq | BinaryOp::EqEq => self.equality(&binary.left, &binary.right, truthy, binary.op),
                BinaryOp::NotEqEq | BinaryOp::NotEq => self.equality(&binary.left, &binary.right, !truthy, binary.op),
                BinaryOp::InstanceOf => self.instance_test(&binary.left, &binary.right, truthy).into_iter().collect(),
                BinaryOp::In => self.in_test(&binary.left, &binary.right, truthy).into_iter().collect(),
                _ => Vec::new(),
            },
            Expr::Call(call) => self.is_array_test(call, truthy).into_iter().collect(),
            Expr::Ident(_) | Expr::Member(_) => {
                let Some((symbol, ty)) = self.reference(test) else { return Vec::new() };
                let kept = self.filter(ty, |types, member| truthiness(types.get(member)) != Some(!truthy));
                vec![(symbol, kept)]
            }
            _ => Vec::new(),
        }
    }

    fn both(&mut self, left: &Expr, right: &Expr, truthy: bool) -> Vec<Fact> {
        let mut facts = self.facts(left, truthy);
        self.push_facts(facts.clone());
        facts.extend(self.facts(right, truthy));
        self.pop_facts();
        facts
    }

    /// `left == right` when `equal`, `left != right` otherwise, `loose` for `==` and `!=`.
    fn equality(&mut self, left: &Expr, right: &Expr, equal: bool, op: BinaryOp) -> Vec<Fact> {
        let loose = matches!(op, BinaryOp::EqEq | BinaryOp::NotEq);
        if let Some(fact) = self.typeof_test(left, right, equal).or_else(|| self.typeof_test(right, left, equal)) {
            return vec![fact];
        }
        // `name.key === literal`: a discriminant of the name's union.
        for (member, other) in [(left, right), (right, left)] {
            if let (Expr::Member(_), Expr::Lit(lit)) = (member, other) {
                let value = self.literal_type(lit);
                if let Some(fact) = self.discriminant_fact(member, value, equal) {
                    return vec![fact];
                }
            }
        }
        let (name, other) = match (self.reference(left), self.reference(right)) {
            (Some(name), _) if !is_undefined(left) => (name, right),
            (_, Some(name)) if !is_undefined(right) => (name, left),
            _ => return Vec::new(),
        };
        let (symbol, ty) = name;
        let matched: Option<TypeId> = if is_undefined(other) {
            Some(well_known::UNDEFINED)
        } else if let Expr::Lit(Lit::Null(_)) = other {
            Some(well_known::NULL)
        } else if let Expr::Lit(lit) = other {
            Some(self.literal_type(lit))
        } else {
            None
        };
        let Some(value) = matched else { return Vec::new() };
        let nullish = value == well_known::NULL || value == well_known::UNDEFINED;
        let kept = if equal {
            if loose && nullish {
                self.filter(ty, |_, m| m == well_known::NULL || m == well_known::UNDEFINED)
            } else if self.types.members(ty).contains(&value) || nullish || self.assignable(value, ty) {
                value
            } else {
                ty
            }
        } else if nullish {
            self.filter(ty, |_, m| m != value && !(loose && (m == well_known::NULL || m == well_known::UNDEFINED)))
        } else {
            self.filter(ty, |_, m| m != value)
        };
        vec![(symbol, kept)]
    }

    /// `typeof name === "tag"`.
    fn typeof_test(&mut self, operand: &Expr, tag: &Expr, equal: bool) -> Option<Fact> {
        let Expr::Unary(unary) = operand else { return None };
        if unary.op != UnaryOp::TypeOf {
            return None;
        }
        let Expr::Lit(Lit::Str(tag)) = tag else { return None };
        let tag = tag.value.to_string_lossy().into_owned();
        let (symbol, ty) = self.reference(&unary.arg)?;
        if ty == well_known::UNKNOWN {
            return equal.then(|| (symbol, self.typeof_type(&tag)));
        }
        let kept = self.filter(ty, |types, member| (typeof_tag(types.get(member)) == tag) == equal);
        Some((symbol, kept))
    }

    /// The type of an `unknown` value whose `typeof` is `tag`: `object` reads as an object of no known field, or
    /// `null`.
    fn typeof_type(&mut self, tag: &str) -> TypeId {
        match tag {
            "string" => well_known::STRING,
            "number" => well_known::NUMBER,
            "boolean" => well_known::BOOLEAN,
            "bigint" => well_known::BIGINT,
            "undefined" => well_known::UNDEFINED,
            "object" => {
                let object = self.types.intern(Type::Object { properties: Vec::new(), calls: Vec::new() });
                self.types.union(&[object, well_known::NULL])
            }
            // Functions and symbols come with the library's declarations.
            _ => well_known::ERROR,
        }
    }

    /// `name instanceof C`: where it holds, a value of a class, whose type comes with classes (T013) and reads as
    /// the error type; the members of a union that are objects otherwise.
    fn instance_test(&mut self, operand: &Expr, class: &Expr, truthy: bool) -> Option<Fact> {
        let (symbol, ty) = self.reference(operand)?;
        let class_instance = self.instance_of_class(class);
        if !truthy {
            // Where it does not hold, the members that are instances of the class are gone.
            let instance = class_instance?;
            let members = self.types.members(ty);
            let kept: Vec<TypeId> = members.into_iter().filter(|m| !self.assignable(*m, instance)).collect();
            return Some((symbol, self.types.union(&kept)));
        }
        if let Some(instance) = class_instance {
            return Some((symbol, instance));
        }
        let objects = self.filter(ty, |types, member| matches!(types.get(member), Type::Object { .. }));
        let kept = if objects == well_known::NEVER || ty == well_known::UNKNOWN { well_known::ERROR } else { objects };
        Some((symbol, kept))
    }

    /// `"key" in name`, as the official compiler narrows it: the members of a union that have the key (or that do
    /// not, where it does not hold); an object without the key, or `unknown`, gains it with the type `unknown`.
    fn in_test(&mut self, key: &Expr, operand: &Expr, truthy: bool) -> Option<Fact> {
        let Expr::Lit(Lit::Str(key)) = key else { return None };
        let key = key.value.to_string_lossy().into_owned();
        let (symbol, ty) = self.reference(operand)?;
        if ty == well_known::ERROR {
            return None;
        }
        let has = |types: &crate::intern::Interner, member: TypeId| matches!(types.get(member), Type::Object { properties, .. } if properties.iter().any(|p| p.name == key));
        if matches!(self.types.get(ty), Type::Union(_)) {
            let kept = self.filter(ty, |types, member| has(types, member) == truthy);
            return Some((symbol, kept));
        }
        if !truthy || has(&self.types, ty) {
            return None;
        }
        let (mut properties, calls) = match self.types.get(ty).clone() {
            Type::Object { properties, calls } => (properties, calls),
            Type::Unknown => (Vec::new(), Vec::new()),
            _ => return None,
        };
        properties.push(crate::intern::Property {
            name: key,
            ty: well_known::UNKNOWN,
            optional: false,
            readonly: false,
            access: crate::intern::Access::Public,
        });
        properties.sort_by(|a, b| a.name.cmp(&b.name));
        Some((symbol, self.types.intern(Type::Object { properties, calls })))
    }

    /// `Array.isArray(name)`: an array of `unknown` for `unknown`, the array members of a union otherwise.
    fn is_array_test(&mut self, call: &rtc_swc::ast::CallExpr, truthy: bool) -> Option<Fact> {
        let rtc_swc::ast::Callee::Expr(callee) = &call.callee else { return None };
        let Expr::Member(member) = callee.as_ref() else { return None };
        let is_array = matches!(member.obj.as_ref(), Expr::Ident(o) if &*o.sym == "Array" && self.lookup("Array").is_none())
            && matches!(&member.prop, rtc_swc::ast::MemberProp::Ident(p) if &*p.sym == "isArray");
        let [argument] = call.args.as_slice() else { return None };
        if !is_array {
            return None;
        }
        let (symbol, ty) = self.reference(&argument.expr)?;
        let array = |types: &crate::intern::Interner, m: TypeId| {
            matches!(types.get(m), Type::Array { .. } | Type::Tuple { .. })
        };
        if ty == well_known::UNKNOWN {
            return truthy
                .then(|| (symbol, self.types.intern(Type::Array { element: well_known::UNKNOWN, readonly: false })));
        }
        let kept = self.filter(ty, |types, member| array(types, member) == truthy);
        Some((symbol, kept))
    }

    /// The symbol a name refers to and its type at this point.
    fn reference(&mut self, expr: &Expr) -> Option<(usize, TypeId)> {
        let symbol = match expr {
            Expr::Ident(ident) => self.lookup(&ident.sym)?,
            Expr::Member(_) => self.path_symbol(expr, true)?,
            _ => return None,
        };
        Some((symbol, self.narrowed(symbol).unwrap_or(self.symbols[symbol].ty)))
    }

    /// The symbol a condition gave the property read `root.a.b`, if any.
    pub(crate) fn narrowed_path(&self, member: &rtc_swc::ast::MemberExpr) -> Option<usize> {
        let (root, path) = member_path(member)?;
        let root = self.lookup(&root)?;
        self.path_symbols.get(&(root, path)).copied()
    }

    /// The symbol of a property read `root.a.b` whose root is a name: found, or made (when `create`) with the
    /// read's type as its declared type.
    pub(crate) fn path_symbol(&mut self, expr: &Expr, create: bool) -> Option<usize> {
        let (root, path) = property_path(expr)?;
        let root = self.lookup(&root)?;
        if let Some(symbol) = self.path_symbols.get(&(root, path.clone())) {
            return Some(*symbol);
        }
        if !create {
            return None;
        }
        let ty = self.ir.type_of(self.file, expr)?;
        let index = self.symbols.len();
        let mut symbol = self.symbols[root].clone();
        symbol.ty = ty;
        symbol.name = format!("{}.{path}", symbol.name);
        symbol.alias = None;
        self.symbols.push(symbol);
        self.path_symbols.insert((root, path), index);
        Some(index)
    }

    /// After an assignment to `name`, the property reads rooted at it hold their declared types again.
    pub(crate) fn forget_paths(&mut self, root: usize) {
        let paths: Vec<usize> =
            self.path_symbols.iter().filter(|((r, _), _)| *r == root).map(|(_, symbol)| *symbol).collect();
        for symbol in paths {
            let declared = self.symbols[symbol].ty;
            self.narrow_to(symbol, declared);
        }
    }

    /// The members of `ty` that `keep` keeps, `boolean` split into `true` and `false`.
    fn filter(&mut self, ty: TypeId, keep: impl Fn(&crate::intern::Interner, TypeId) -> bool) -> TypeId {
        if ty == well_known::ERROR {
            return ty;
        }
        let mut members = Vec::new();
        for member in self.types.members(ty) {
            if member == well_known::BOOLEAN {
                members.extend([well_known::TRUE, well_known::FALSE]);
            } else {
                members.push(member);
            }
        }
        let kept: Vec<TypeId> = members.into_iter().filter(|m| keep(&self.types, *m)).collect();
        self.types.union(&kept)
    }

    /// The type of a literal.
    pub fn literal_type(&mut self, lit: &Lit) -> TypeId {
        match lit {
            Lit::Num(n) => self.types.intern(Type::NumberLiteral(n.value.to_bits())),
            Lit::Str(s) => self.types.intern(Type::StringLiteral(s.value.to_string_lossy().into_owned())),
            Lit::Bool(b) => self.types.intern(Type::BooleanLiteral(b.value)),
            Lit::Null(_) => well_known::NULL,
            Lit::BigInt(_) => well_known::BIGINT,
            _ => well_known::ERROR,
        }
    }
}

fn is_undefined(expr: &Expr) -> bool {
    matches!(expr, Expr::Ident(ident) if &*ident.sym == "undefined")
}

/// Whether every value of `ty` is truthy (`Some(true)`), falsy (`Some(false)`), or either (`None`).
fn truthiness(ty: &Type) -> Option<bool> {
    match ty {
        Type::Undefined | Type::Null | Type::Void => Some(false),
        Type::BooleanLiteral(value) => Some(*value),
        Type::NumberLiteral(bits) => Some(f64::from_bits(*bits) != 0.0 && !f64::from_bits(*bits).is_nan()),
        Type::StringLiteral(text) => Some(!text.is_empty()),
        Type::Object { .. } | Type::Array { .. } | Type::Tuple { .. } => Some(true),
        _ => None,
    }
}

/// The result of `typeof` for a value of `ty`.
fn typeof_tag(ty: &Type) -> &'static str {
    match ty {
        Type::String | Type::StringLiteral(_) => "string",
        Type::Number | Type::NumberLiteral(_) => "number",
        Type::Boolean | Type::BooleanLiteral(_) => "boolean",
        Type::BigInt => "bigint",
        Type::Undefined | Type::Void => "undefined",
        Type::Object { calls, .. } if !calls.is_empty() => "function",
        _ => "object",
    }
}

/// The names assigned in `stmt`, outside nested functions.
pub(crate) fn assigned_in(stmt: &rtc_swc::ast::Stmt, out: &mut Vec<String>) {
    use rtc_swc::ast::{Decl, Stmt};
    match stmt {
        Stmt::Expr(expr) => assigned_in_expr(&expr.expr, out),
        Stmt::Block(block) => block.stmts.iter().for_each(|s| assigned_in(s, out)),
        Stmt::If(branch) => {
            assigned_in_expr(&branch.test, out);
            assigned_in(&branch.cons, out);
            if let Some(alt) = &branch.alt {
                assigned_in(alt, out);
            }
        }
        Stmt::While(_) | Stmt::DoWhile(_) | Stmt::For(_) | Stmt::ForOf(_) | Stmt::ForIn(_) => {
            assigned_in_loop(stmt, out);
        }
        Stmt::Labeled(labeled) => assigned_in(&labeled.body, out),
        Stmt::Switch(switch) => switch.cases.iter().flat_map(|c| &c.cons).for_each(|s| assigned_in(s, out)),
        Stmt::Try(attempt) => {
            attempt.block.stmts.iter().for_each(|s| assigned_in(s, out));
            if let Some(handler) = &attempt.handler {
                handler.body.stmts.iter().for_each(|s| assigned_in(s, out));
            }
            if let Some(finalizer) = &attempt.finalizer {
                finalizer.stmts.iter().for_each(|s| assigned_in(s, out));
            }
        }
        Stmt::Return(ret) => ret.arg.iter().for_each(|e| assigned_in_expr(e, out)),
        Stmt::Throw(throw) => assigned_in_expr(&throw.arg, out),
        Stmt::Decl(Decl::Var(var)) => {
            var.decls.iter().filter_map(|d| d.init.as_deref()).for_each(|e| assigned_in_expr(e, out));
        }
        _ => {}
    }
}

/// The names a loop statement assigns.
fn assigned_in_loop(stmt: &rtc_swc::ast::Stmt, out: &mut Vec<String>) {
    use rtc_swc::ast::{ForHead, Stmt, VarDeclOrExpr};
    match stmt {
        Stmt::While(looping) => {
            assigned_in_expr(&looping.test, out);
            assigned_in(&looping.body, out);
        }
        Stmt::DoWhile(looping) => {
            assigned_in(&looping.body, out);
            assigned_in_expr(&looping.test, out);
        }
        Stmt::For(looping) => {
            if let Some(VarDeclOrExpr::Expr(init)) = &looping.init {
                assigned_in_expr(init, out);
            }
            looping.test.iter().chain(&looping.update).for_each(|e| assigned_in_expr(e, out));
            assigned_in(&looping.body, out);
        }
        Stmt::ForOf(looping) => {
            if let ForHead::Pat(pat) = &looping.left {
                let mut names = Vec::new();
                crate::patterns::pattern_names(pat, &mut names);
                out.extend(names.into_iter().map(|(name, _)| name));
            }
            assigned_in(&looping.body, out);
        }
        Stmt::ForIn(looping) => assigned_in(&looping.body, out),
        _ => {}
    }
}

fn assigned_in_expr(expr: &Expr, out: &mut Vec<String>) {
    use rtc_swc::ast::{AssignTarget, MemberProp, PropOrSpread, SimpleAssignTarget};
    match expr {
        Expr::Assign(assign) => {
            if let AssignTarget::Simple(SimpleAssignTarget::Ident(binding)) = &assign.left {
                out.push(binding.id.sym.to_string());
            }
            assigned_in_expr(&assign.right, out);
        }
        Expr::Update(update) => {
            if let Expr::Ident(ident) = update.arg.as_ref() {
                out.push(ident.sym.to_string());
            }
        }
        Expr::Bin(binary) => {
            assigned_in_expr(&binary.left, out);
            assigned_in_expr(&binary.right, out);
        }
        Expr::Unary(unary) => assigned_in_expr(&unary.arg, out),
        Expr::Paren(paren) => assigned_in_expr(&paren.expr, out),
        Expr::Seq(seq) => seq.exprs.iter().for_each(|e| assigned_in_expr(e, out)),
        Expr::Cond(cond) => [&cond.test, &cond.cons, &cond.alt].into_iter().for_each(|e| assigned_in_expr(e, out)),
        Expr::Call(call) => {
            if let rtc_swc::ast::Callee::Expr(callee) = &call.callee {
                assigned_in_expr(callee, out);
            }
            call.args.iter().for_each(|a| assigned_in_expr(&a.expr, out));
        }
        Expr::Member(member) => {
            assigned_in_expr(&member.obj, out);
            if let MemberProp::Computed(computed) = &member.prop {
                assigned_in_expr(&computed.expr, out);
            }
        }
        Expr::Array(array) => array.elems.iter().flatten().for_each(|e| assigned_in_expr(&e.expr, out)),
        Expr::Object(object) => {
            for prop in &object.props {
                if let PropOrSpread::Prop(prop) = prop
                    && let rtc_swc::ast::Prop::KeyValue(kv) = prop.as_ref()
                {
                    assigned_in_expr(&kv.value, out);
                }
            }
        }
        Expr::Tpl(template) => template.exprs.iter().for_each(|e| assigned_in_expr(e, out)),
        Expr::TsAs(e) => assigned_in_expr(&e.expr, out),
        Expr::TsNonNull(e) => assigned_in_expr(&e.expr, out),
        Expr::TsSatisfies(e) => assigned_in_expr(&e.expr, out),
        _ => {}
    }
}

impl Checker {
    /// At the head of a loop, a name its body assigns may hold, on a later turn, any value of its declared type: its
    /// narrowing from before the loop is dropped, until the block ends. Its type on entry is kept for
    /// [`Self::join_loop_assignments`].
    pub fn widen_loop_assignments(&mut self, body: &rtc_swc::ast::Stmt) {
        let mut names = Vec::new();
        assigned_in(body, &mut names);
        let entries: Vec<Fact> = names
            .iter()
            .filter_map(|name| self.lookup(name))
            .filter_map(|index| self.narrowed(index).map(|ty| (index, ty)))
            .collect();
        let facts: Vec<Fact> = entries.iter().map(|(index, _)| (*index, self.symbols[*index].ty)).collect();
        if !facts.is_empty() {
            self.push_facts(facts);
        }
        self.loop_entries.push(entries);
    }

    /// At the end of a loop's body: each name the body assigns holds, after the loop, what it held on entry or
    /// what the body left in it (as the official compiler joins the types of a loop's back edge).
    pub fn join_loop_assignments(&mut self) -> Vec<Fact> {
        let entries = self.loop_entries.pop().unwrap_or_default();
        entries
            .into_iter()
            .map(|(index, entry)| {
                let end = self.narrowed(index).unwrap_or(self.symbols[index].ty);
                (index, self.types.union(&[entry, end]))
            })
            .collect()
    }
}

/// The root name and the path of a chain of property reads, `a.b.c` as `("a", "b.c")`.
fn property_path(expr: &Expr) -> Option<(String, String)> {
    let Expr::Member(member) = expr else { return None };
    member_path(member)
}

/// [`property_path`] of a property read.
pub(crate) fn member_path(member: &rtc_swc::ast::MemberExpr) -> Option<(String, String)> {
    let rtc_swc::ast::MemberProp::Ident(name) = &member.prop else { return None };
    match member.obj.as_ref() {
        Expr::Ident(root) => Some((root.sym.to_string(), name.sym.to_string())),
        inner => {
            let (root, path) = property_path(inner)?;
            Some((root, format!("{path}.{}", name.sym)))
        }
    }
}
