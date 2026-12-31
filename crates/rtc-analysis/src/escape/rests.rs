//! The rest parameters of what a call calls: the arguments that the caller puts in an array.

use rtc_swc::ast::Expr;
use rtc_types::intern::{Type, TypeId, is_construct_key};

use crate::escape::lower::Lower;
use crate::escape::ops::{AllocationKind, Argument, CalleeOp, Op};
use crate::model::{Body, FunctionId, Model, Node, Param};

impl Lower<'_, '_> {
    /// The position of the rest parameter of what a call calls, whose type is `ty`: the caller goes by the type, which
    /// can ask for other parameters than the function has.
    pub fn rest(&self, callees: &[CalleeOp], ty: Option<TypeId>) -> Option<usize> {
        let types = &self.model.program.types;
        let calls = |member: TypeId| {
            let shape = match types.get(member) {
                Type::Instance { generic, .. } => types.generic_body(*generic),
                _ => member,
            };
            let Type::Object { calls, .. } = types.get(shape) else { return None };
            (!calls.is_empty()).then_some(calls)
        };
        if let Some(calls) = ty.and_then(|ty| types.members(ty).into_iter().find_map(calls)) {
            return calls.iter().find_map(|call| call.params.iter().position(|param| param.rest));
        }
        callees.iter().find_map(|callee| match callee {
            CalleeOp::Functions(ids) => ids.iter().find_map(|id| rest_position(self.model, *id)),
            _ => None,
        })
    }

    /// The position of the rest parameter of the constructor that a `new` at `node` calls through the value `callee`.
    pub fn rest_of_constructor(&self, callee: &Expr, node: Node) -> Option<usize> {
        let program = self.model.program;
        if let Some(joined) = program.union_signature(self.file, node.span()) {
            return self.rest(&[], Some(joined));
        }
        let of_member = |member: TypeId| {
            if let Some(class) = program.classes.iter().find(|class| class.value == member) {
                let mut calls = class.overloads.iter().chain([&class.construct]);
                return calls.find_map(|call| call.params.iter().position(|param| param.rest));
            }
            let shape = match program.types.get(member) {
                Type::Instance { generic, .. } => program.types.generic_body(*generic),
                _ => member,
            };
            let Type::Object { properties, .. } = program.types.get(shape) else { return None };
            let construct = properties.iter().find(|property| is_construct_key(&property.name))?;
            self.rest(&[], Some(construct.ty))
        };
        program.types.members(self.type_of(callee)?).into_iter().find_map(of_member)
    }

    /// The arguments with those from the position `rest` on in the array the caller makes of them at `node`.
    pub fn packed(&mut self, mut arguments: Vec<Argument>, rest: Option<usize>, node: Node) -> Vec<Argument> {
        let Some(rest) = rest else { return arguments };
        let array = self.site(node, AllocationKind::Array);
        for (position, argument) in arguments.iter().enumerate() {
            if position >= rest || argument.spread {
                let value = if argument.spread { self.load(argument.value) } else { argument.value };
                self.push(Op::Store { value, object: array });
            }
        }
        arguments.truncate(rest);
        while arguments.len() < rest {
            arguments.push(Argument { value: self.nothing(), spread: false, ty: None });
        }
        arguments.push(Argument { value: array, spread: true, ty: None });
        arguments
    }
}

/// The position of the rest parameter of the function `id`; the constructor a class does not write has that of its
/// superclass.
pub fn rest_position(model: &Model<'_>, id: FunctionId) -> Option<usize> {
    let own = |id: FunctionId| {
        let is_rest = |param: &Param<'_>| matches!(param, Param::Pattern(rtc_swc::ast::Pat::Rest(_)));
        model.functions[id].params.iter().position(is_rest)
    };
    let Body::Class(_) = model.functions[id].body else { return own(id) };
    let ancestry = model.functions[id].class.map(|class| model.ancestry(class)).unwrap_or_default();
    let mut constructors = ancestry.iter().filter_map(|class| Some(model.classes[*class].as_ref()?.constructor));
    let is_written = |id: &FunctionId| match model.functions[*id].body {
        Body::Class(class) => {
            class.body.iter().any(|m| matches!(m, rtc_swc::ast::ClassMember::Constructor(c) if c.body.is_some()))
        }
        _ => false,
    };
    constructors.find(is_written).and_then(own)
}
