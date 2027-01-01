//! The instantiations of the methods of the classes: those of a generic one for each list of type arguments that the
//! calls of its name give it.

use rtc_types::intern::{Type, TypeId, well_known};
use rtc_types::relate::Relations;

use crate::called::{is_of_another, method_arguments};
use crate::model::{ClassId, FunctionId, MethodInfo};
use crate::mono::{Maker, MethodCall, outer, scope};
use crate::subst::{Env, apply};

/// A generic method with the type arguments around it.
pub(super) struct Generic {
    function: FunctionId,
    name: String,
    /// The class of its object; none for a static one.
    of: Option<ClassId>,
    env: Env,
    /// How many of the calls of its name have given it their type arguments.
    done: usize,
}

impl Maker<'_, '_> {
    /// Instantiates the reached methods of every class, those with type parameters for each list given to a method
    /// of their name since the last time.
    pub(super) fn class_methods(&mut self) {
        let model = self.model;
        let (mut of_objects, known) = std::mem::take(&mut self.of_objects);
        for method in &mut of_objects {
            self.each_list(method);
        }
        for at in known..self.mono.classes.len() {
            let (class, env) = self.mono.classes[at].clone();
            let Some(info) = &model.classes[class] else { continue };
            for method in &info.methods {
                if !method.is_static && !self.fits_receiver(class, &method.name, &env) {
                    continue;
                }
                let of = (!method.is_static).then_some(class);
                let env = if method.is_static { outer(model, Some(info.parent), &env) } else { env.clone() };
                of_objects.extend(self.method(method, of, env));
            }
        }
        self.of_objects = (of_objects, self.mono.classes.len());
        self.of_classes = Some(match self.of_classes.take() {
            Some(mut statics) => {
                for method in &mut statics {
                    self.each_list(method);
                }
                statics
            }
            None => self.static_methods(),
        });
    }

    /// Instantiates the reached static methods of the classes that are not in generic code.
    fn static_methods(&mut self) -> Vec<Generic> {
        let model = self.model;
        let classes = self.reach.classes.iter().filter_map(|class| model.classes[*class].as_ref());
        let outside = classes.filter(|info| scope(model, info.parent).is_empty());
        let statics = outside.flat_map(|info| &info.methods).filter(|method| method.is_static);
        statics.filter_map(|method| self.method(method, None, Vec::new())).collect()
    }

    /// Whether an object of `class` with the type arguments `env` has the type that the `this` parameter of its method
    /// `name` declares. No call reaches the method of another one, whose code may have no sense.
    fn fits_receiver(&mut self, class: ClassId, name: &str, env: &Env) -> bool {
        let types = &mut self.mono.types;
        let instance = self.model.program.classes[class].instance;
        let method = self.model.properties_of(class).iter().find(|property| property.name == name);
        let Some(Type::Object { calls, .. }) = method.map(|method| types.get(method.ty)) else { return true };
        let wanted: Vec<TypeId> = calls.iter().filter_map(|call| call.this).collect();
        if wanted.is_empty() || wanted.len() < calls.len() {
            return true;
        }
        let object = apply(types, instance, env);
        // Nothing makes an object with a value of `never` in it.
        if types.declared_properties(object).iter().any(|property| property.ty == well_known::NEVER) {
            return false;
        }
        let mut relations = Relations::default();
        wanted.into_iter().any(|this| {
            let this = apply(types, this, env);
            relations.would_fit(types, object, this)
        })
    }

    /// The instantiations of `method`, one of the objects of the class `of` unless it is static; the method when the
    /// calls found later may ask for more.
    fn method(&mut self, method: &MethodInfo, of: Option<ClassId>, env: Env) -> Option<Generic> {
        let function = method.function.filter(|f| self.reach.functions.contains(f))?;
        if !self.is_generic(function) {
            self.instance(function, env);
            return None;
        }
        let mut generic = Generic { function, name: method.name.clone(), of, env, done: 0 };
        self.each_list(&mut generic);
        Some(generic)
    }

    /// The instantiations of `generic` for the calls of its name that came since the last time.
    fn each_list(&mut self, generic: &mut Generic) {
        let Generic { function, name, of, env, done } = generic;
        let model = self.model;
        let all = self.called.get(name).map_or(&[][..], Vec::as_slice);
        let new = all[*done..].to_vec();
        *done = all.len();
        let own = &model.functions[*function].type_params;
        let mut made = Vec::<Env>::new();
        for at in new {
            let receiver = self.methods[at].receiver;
            if of.is_some_and(|class| !self.reaches(receiver, class)) {
                continue;
            }
            let MethodCall { arguments, called, .. } = &self.methods[at];
            let (types, call) = (&mut self.mono.types, (&**arguments, called.as_ref()));
            if of.is_some_and(|class| is_of_another(model, types, (class, name, env), call)) {
                continue;
            }
            let arguments = method_arguments(model, types, (*function, env), call);
            made.push(env.iter().cloned().chain(own.iter().cloned().zip(arguments)).collect());
        }
        for env in made {
            self.instance(*function, env);
        }
    }
}
