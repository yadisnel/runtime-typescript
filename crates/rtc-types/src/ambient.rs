//! What a declaration without a body may not have, and one with a body needs: the initializers of ambient variables and
//! fields (TS1039, TS1254), those of abstract fields (TS1267) and the bodies of accessors (TS1005).

use rtc_swc::ast::{
    Class, ClassMember, ClassMethod, Decl, Expr, Lit, MethodKind, Module, PropName, TsTypeAnn, UnaryOp, VarDecl,
    VarDeclKind,
};
use rtc_swc::common::{BytePos, Span, Spanned};

use crate::binder::Checker;
use crate::intern::Type;
use crate::walk::{Visit, walk_class, walk_decl, walk_module};

/// A field of a class, whichever way it is written.
struct Field<'a> {
    /// Its name, when an abstract field may have it.
    key: Option<&'a PropName>,
    value: Option<&'a Expr>,
    annotation: Option<&'a TsTypeAnn>,
    is_declared: bool,
    is_readonly: bool,
    is_abstract: bool,
}

/// The walk, which knows whether the place it is at is ambient.
struct Declarations<'a> {
    ambient: bool,
    /// The initializers no ambient declaration takes.
    refused: Vec<Span>,
    /// The initializers of constants without a type that are no literal: the member of an enum is one all the same.
    constants: Vec<&'a Expr>,
    /// The names of the abstract fields with a value.
    abstract_values: Vec<&'a PropName>,
    /// Where the body of each accessor without one was expected.
    bodies: Vec<Span>,
}

impl Checker {
    /// Reports the values and the bodies that the declarations of a module have and may not, or the other way round.
    /// It comes after the check of the module, which gives the constants their types.
    pub(crate) fn check_ambient_values(&mut self, module: &Module) {
        let mut found = Declarations {
            ambient: self.ambient,
            refused: Vec::new(),
            constants: Vec::new(),
            abstract_values: Vec::new(),
            bodies: Vec::new(),
        };
        walk_module(&mut found, module);
        for span in found.refused {
            self.report_official(1039, span, "Initializers are not allowed in ambient contexts.".to_owned());
        }
        for value in found.constants {
            if !self.is_enum_member(value) {
                let message = "A 'const' initializer in an ambient context must be a string or numeric literal or literal enum reference.";
                self.report_official(1254, value.span(), message.to_owned());
            }
        }
        for key in found.abstract_values {
            let Some(name) = self.key_text(key) else { continue };
            let message = format!("Property '{name}' cannot have an initializer because it is marked abstract.");
            self.report_official(1267, key.span(), message);
        }
        for span in found.bodies {
            self.report_official(1005, span, "'{' expected.".to_owned());
        }
    }

    /// Whether an expression reads a member of an enum. One of a declared namespace, whose values have no type here,
    /// counts as such.
    fn is_enum_member(&self, value: &Expr) -> bool {
        matches!(value, Expr::Member(_))
            && self.ir.type_of(self.file, value).is_none_or(|ty| matches!(self.types.get(ty), Type::EnumMember { .. }))
    }
}

impl<'a> Declarations<'a> {
    /// Walks what a declaration holds, ambient when the declaration or what is around it is.
    fn within(&mut self, declared: bool, walk: impl FnOnce(&mut Self)) {
        let around = self.ambient;
        self.ambient |= declared;
        walk(self);
        self.ambient = around;
    }

    /// Keeps the initializer of an ambient declaration when nothing of its kind may have it.
    fn initializer(&mut self, value: &'a Expr, constant: bool) {
        if !constant {
            self.refused.push(value.span());
        } else if !is_literal(value) {
            self.constants.push(value);
        }
    }

    fn variables(&mut self, var: &'a VarDecl) {
        for declarator in &var.decls {
            let Some(value) = declarator.init.as_deref() else { continue };
            self.initializer(value, var.kind == VarDeclKind::Const && !is_annotated(&declarator.name));
        }
    }

    fn field(&mut self, field: &Field<'a>) {
        let Some(value) = field.value else { return };
        if self.ambient || field.is_declared {
            self.initializer(value, field.is_readonly && field.annotation.is_none());
        }
        if field.is_abstract {
            self.abstract_values.extend(field.key);
        }
    }

    /// The official compiler places the missing body at the last character of the accessor.
    fn accessor(&mut self, method: &ClassMethod) {
        if method.kind != MethodKind::Method && method.function.body.is_none() && !method.is_abstract && !self.ambient {
            let end = method.span.hi;
            self.bodies.push(Span { lo: BytePos(end.0 - 1), hi: end });
        }
    }
}

impl<'a> Visit<'a> for Declarations<'a> {
    fn decl(&mut self, decl: &'a Decl) {
        let declared = match decl {
            Decl::Var(var) => var.declare,
            Decl::Class(class) => class.declare,
            Decl::TsModule(module) => module.declare,
            _ => false,
        };
        self.within(declared, |v| {
            if let (true, Decl::Var(var)) = (v.ambient, decl) {
                v.variables(var);
            }
            walk_decl(v, decl);
        });
    }

    fn class(&mut self, class: &'a Class) {
        for member in &class.body {
            if let Some(field) = field_of(member) {
                self.field(&field);
            }
            if let ClassMember::Method(method) = member {
                self.accessor(method);
            }
        }
        walk_class(self, class);
    }
}

/// Whether what a declarator binds has a type of its own.
fn is_annotated(name: &rtc_swc::ast::Pat) -> bool {
    match name {
        rtc_swc::ast::Pat::Ident(binding) => binding.type_ann.is_some(),
        rtc_swc::ast::Pat::Array(array) => array.type_ann.is_some(),
        rtc_swc::ast::Pat::Object(object) => object.type_ann.is_some(),
        _ => false,
    }
}

/// Whether an expression is a literal an ambient constant takes its type from: a string, a number with its sign, a
/// boolean or a template without parts.
fn is_literal(value: &Expr) -> bool {
    match value {
        Expr::Lit(literal) => matches!(literal, Lit::Str(_) | Lit::Num(_) | Lit::Bool(_) | Lit::BigInt(_)),
        Expr::Tpl(template) => template.exprs.is_empty(),
        Expr::Unary(unary) => {
            unary.op == UnaryOp::Minus && matches!(unary.arg.as_ref(), Expr::Lit(Lit::Num(_) | Lit::BigInt(_)))
        }
        _ => false,
    }
}

/// What a member of a class says as a field, when it is one.
fn field_of(member: &ClassMember) -> Option<Field<'_>> {
    Some(match member {
        ClassMember::ClassProp(prop) => Field {
            key: Some(&prop.key),
            value: prop.value.as_deref(),
            annotation: prop.type_ann.as_deref(),
            is_declared: prop.declare,
            is_readonly: prop.readonly,
            is_abstract: prop.is_abstract,
        },
        ClassMember::PrivateProp(prop) => Field {
            key: None,
            value: prop.value.as_deref(),
            annotation: prop.type_ann.as_deref(),
            is_declared: false,
            is_readonly: prop.readonly,
            is_abstract: false,
        },
        ClassMember::AutoAccessor(accessor) => Field {
            key: None,
            value: accessor.value.as_deref(),
            annotation: accessor.type_ann.as_deref(),
            is_declared: false,
            is_readonly: false,
            is_abstract: false,
        },
        _ => return None,
    })
}
