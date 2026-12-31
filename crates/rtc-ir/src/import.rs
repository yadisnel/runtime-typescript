//! A function of a module as one of another: each module numbers its shapes, its unions, its bindings and its files, and
//! declares the functions of the others that it names.

use std::collections::HashMap;

use crate::{
    Constant, ConstantObject, Declaration, Field, Function, Global, Module, Op, RuntimeFunction, Shape, Signature,
    Slot, Span, Type, Vtable,
};

fn index(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// `ty`, a type of `from`, with the numbers of `to`.
pub fn ty(from: &Module, to: &mut Module, ty: &Type) -> Type {
    Import::new(from, to).ty(ty)
}

/// `function`, a function of `from`, with the numbers of `to`.
#[must_use]
pub fn function(from: &Module, to: &mut Module, mut function: Function) -> Function {
    let mut import = Import::new(from, to);
    for param in function.params.iter_mut().chain(function.blocks.iter_mut().flat_map(|block| &mut block.params)) {
        param.ty = import.ty(&param.ty);
    }
    function.ret = import.ty(&function.ret);
    function.span = import.span(function.span);
    for call in &mut function.inlined {
        call.span = import.span(call.span);
        call.at = import.span(call.at);
    }
    for inst in function.blocks.iter_mut().flat_map(|block| &mut block.insts) {
        inst.span = import.span(inst.span);
        import.op(&mut inst.op);
    }
    function
}

/// Gives `to` the shape `shape` of `from`, unless it has it.
pub fn shape(from: &Module, to: &mut Module, shape: u32) {
    Import::new(from, to).shape(shape);
}

/// Declares in `to` the function `name` of `from`, unless it has it.
pub fn declaration(from: &Module, to: &mut Module, name: &str) {
    Import::new(from, to).declare(name);
}

/// The numbers that `to` gives to what `from` declares.
struct Import<'m> {
    from: &'m Module,
    to: &'m mut Module,
    shapes: HashMap<u32, u32>,
    unions: HashMap<u32, u32>,
    vtables: HashMap<u32, u32>,
}

impl<'m> Import<'m> {
    fn new(from: &'m Module, to: &'m mut Module) -> Self {
        Self { from, to, shapes: HashMap::new(), unions: HashMap::new(), vtables: HashMap::new() }
    }

    fn span(&mut self, span: Span) -> Span {
        let name = &self.from.files[span.file as usize];
        let known = self.to.files.iter().position(|file| file == name);
        let file = known.unwrap_or_else(|| {
            self.to.files.push(name.clone());
            self.to.files.len() - 1
        });
        Span { file: index(file), ..span }
    }

    fn ty(&mut self, ty: &Type) -> Type {
        match ty {
            Type::Struct(shape) => Type::Struct(self.shape(*shape)),
            Type::Union(union) => Type::Union(self.union(*union)),
            Type::Array(element) => Type::array(self.ty(element)),
            Type::Promise(value) => Type::promise(self.ty(value)),
            Type::Closure(signature) => Type::Closure(Box::new(self.signature(signature))),
            ty => ty.clone(),
        }
    }

    fn signature(&mut self, signature: &Signature) -> Signature {
        let params = signature.params.iter().map(|ty| self.ty(ty)).collect();
        Signature::new(params, self.ty(&signature.ret)).with_rest(signature.rest).with_receiver(signature.receiver)
    }

    /// The shape with the same name and the same fields; a new one when there is none.
    fn shape(&mut self, id: u32) -> u32 {
        if let Some(known) = self.shapes.get(&id) {
            return *known;
        }
        let shape = &self.from.shapes[id as usize];
        let known = self.to.shapes.iter().position(|other| self.is_same(shape, other));
        if let Some(known) = known.map(index) {
            self.shapes.insert(id, known);
            return known;
        }
        // The shape of the superclass goes before, and a field can be of the shape itself.
        let extends = shape.extends.map(|base| self.shape(base));
        let new = index(self.to.shapes.len());
        self.shapes.insert(id, new);
        self.to.shapes.push(Shape { name: shape.name.clone(), extends, vtable: None, fields: Vec::new() });
        let fields = shape.fields.iter().map(|field| Field { ty: self.ty(&field.ty), ..field.clone() });
        let fields = fields.collect();
        let vtable = shape.vtable.map(|vtable| self.vtable(vtable));
        let made = &mut self.to.shapes[new as usize];
        (made.fields, made.vtable) = (fields, vtable);
        new
    }

    /// Whether `other`, a shape of the target, is `shape`.
    fn is_same(&self, shape: &Shape, other: &Shape) -> bool {
        let alike = |(a, b): (&Field, &Field)| {
            a.name == b.name && a.optional == b.optional && self.from.identity(&a.ty) == self.to.identity(&b.ty)
        };
        shape.name == other.name
            && shape.vtable.is_some() == other.vtable.is_some()
            && shape.fields.len() == other.fields.len()
            && shape.fields.iter().zip(&other.fields).all(alike)
    }

    fn union(&mut self, id: u32) -> u32 {
        if let Some(known) = self.unions.get(&id) {
            return *known;
        }
        let members: Vec<Type> = self.from.unions[id as usize].iter().map(|ty| self.ty(ty)).collect();
        // One of the members can be of a shape with a field of this same union.
        if let Some(known) = self.unions.get(&id) {
            return *known;
        }
        let known = self.to.unions.iter().position(|other| *other == members);
        let new = index(known.unwrap_or_else(|| {
            self.to.unions.push(members);
            self.to.unions.len() - 1
        }));
        self.unions.insert(id, new);
        new
    }

    fn vtable(&mut self, id: u32) -> u32 {
        if let Some(known) = self.vtables.get(&id) {
            return *known;
        }
        let vtable = &self.from.vtables[id as usize];
        let extends = vtable.extends.map(|base| self.vtable(base));
        let mut slots = Vec::new();
        for slot in &vtable.slots {
            if let Some(function) = &slot.function {
                self.declare(function);
            }
            slots.push(Slot { signature: self.signature(&slot.signature), ..slot.clone() });
        }
        let new = index(self.to.vtables.len());
        self.to.vtables.push(Vtable { extends, slots });
        self.vtables.insert(id, new);
        new
    }

    /// Declares `function`, unless the target has it.
    fn declare(&mut self, function: &str) {
        if self.to.signature_of(function).is_some() {
            return;
        }
        if let Some(signature) = self.from.signature_of(function) {
            let signature = self.signature(&signature);
            self.to.declarations.push(Declaration { name: function.to_owned(), signature });
        }
    }

    fn global(&mut self, id: u32) -> u32 {
        let global = &self.from.globals[id as usize];
        let known = self.to.globals.iter().position(|other| other.name == global.name);
        index(known.unwrap_or_else(|| {
            let global = Global { name: global.name.clone(), ty: self.ty(&global.ty), external: true };
            self.to.globals.push(global);
            self.to.globals.len() - 1
        }))
    }

    /// The same objects, of the types of the target.
    fn constant(&mut self, id: u32) -> u32 {
        let objects = &self.from.constants[id as usize].objects;
        let objects = objects.iter().map(|o| ConstantObject { ty: self.ty(&o.ty), items: o.items.clone() }).collect();
        self.to.constants.push(Constant { objects });
        index(self.to.constants.len() - 1)
    }

    fn runtime(&mut self, name: &str) {
        if self.to.runtime_function(name).is_none() {
            let function = self.from.runtime_function(name).cloned();
            let function = function.map(|f| RuntimeFunction { signature: self.signature(&f.signature), ..f });
            self.to.runtime.extend(function);
        }
    }

    fn op(&mut self, op: &mut Op) {
        match op {
            Op::Convert { ty, .. } | Op::Alloc { ty, .. } | Op::PromiseNew { ty, .. } => *ty = self.ty(ty),
            Op::FrameSpace(types) => *types = types.iter().map(|ty| self.ty(ty)).collect(),
            Op::MakeUnion { union, .. } | Op::IntOrNull { union, .. } => *union = self.union(*union),
            Op::InstanceOf { shape, .. } | Op::CheckedCast { shape, .. } => *shape = self.shape(*shape),
            Op::ShapeIndex { shapes, .. } => *shapes = shapes.iter().map(|shape| self.shape(*shape)).collect(),
            Op::LoadGlobal(global) | Op::StoreGlobal { global, .. } => *global = self.global(*global),
            Op::Call { function, .. } | Op::MakeClosure { function, .. } => self.declare(function),
            Op::PromiseWait { resume, .. } => self.declare(resume),
            Op::LoadConstant(constant) => *constant = self.constant(*constant),
            Op::CallRuntime { function, .. } => self.runtime(function),
            _ => {}
        }
    }
}
