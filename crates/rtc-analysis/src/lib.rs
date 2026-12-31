//! rt's whole-program analysis: on the typed IR it computes what makes the code fast. Each pass reads the
//! IR and gives tables keyed by the nodes of the IR; none changes it. A pass that cannot prove a fact takes the safe
//! choice.

#![forbid(unsafe_code)]

pub mod called;
pub mod collect;
pub mod compat;
pub mod concat;
pub mod dce;
pub mod devirt;
pub mod escape;
pub mod explain;
pub mod fusion;
pub mod graph;
pub mod inherited;
pub mod inline;
pub mod inspect;
pub mod int_infer;
pub mod json_schema;
mod key_order;
pub mod layout;
pub mod matching;
pub mod model;
pub mod mono;
pub mod natives;
pub mod parallel;
pub mod proto;
pub mod purity;
pub mod reach;
pub mod repr;
pub mod rows;
pub mod served;
mod shape_names;
pub mod shapes;
pub mod stale;
mod stale_stmts;
mod stale_walk;
pub mod subst;
pub mod templates;
pub mod text_forms;
pub mod unread;
pub mod unset_fields;
pub mod uses;
pub mod validated;

use std::collections::BTreeSet;

use rtc_types::ir::Program;
use rtc_types::{APPLICATION, HANDLE};

use crate::model::{FunctionId, Model};
use crate::parallel::Workers;
use crate::reach::{Reach, Receivers};
use crate::shapes::Shapes;
use crate::uses::MemberUseKind;

/// What the driver tells the analysis besides the program.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// The exports the server calls with a request, each a file and a name, besides the `fetch` of the default
    /// export of an entry module.
    pub handlers: Vec<(usize, String)>,
    /// The exports that the build calls, outside any request.
    pub started: Vec<(usize, String)>,
    /// The native functions whose declarations have the `nocapture` annotation.
    pub nocapture: BTreeSet<String>,
    /// Whether a person may look at the variables of the program with a debugger: the ones that nothing reads have their
    /// values too.
    pub debugger: bool,
}

/// The tables of a program (`data-model.md`).
#[derive(Debug)]
pub struct Analysis<'p> {
    /// Its functions and classes.
    pub model: Model<'p>,
    /// What runs, before the calls are resolved.
    pub reach: Reach,
    /// What each call calls.
    pub targets: devirt::Targets,
    /// What goes into the executable.
    pub live: dce::Live,
    /// The instantiations of generic code, with the types they make.
    pub mono: mono::Mono,
    /// The layouts of classes and object literals.
    pub shapes: Shapes,
    /// Which calls are inlined.
    pub inlining: inline::Inlining,
    /// How each narrowed place is read.
    pub stale: stale::Stale,
    /// The `number` variables held as `i64`.
    pub integers: int_infer::Integers,
    /// Where each allocation lives.
    pub escape: escape::Escape,
    /// The purity of each function.
    pub purity: purity::Purities,
    /// The chains of `map` and `filter` that run as one loop.
    pub chains: fusion::Chains,
    /// The strings loops build in a buffer.
    pub buffers: concat::Buffers,
}

/// Analyses a program without errors. The result does not depend on `workers`.
#[must_use]
pub fn analyze<'p>(program: &'p Program, options: &Options, workers: &dyn Workers) -> Analysis<'p> {
    let model = Model::new(program);
    // The module of the application exports what the server calls.
    let served = program.modules.iter().filter(|module| module.name == APPLICATION);
    let served = served.map(|module| (module.file, HANDLE.to_owned()));
    let handlers: &Vec<_> = &options.handlers.iter().cloned().chain(served).collect();
    let roots: &Vec<_> = &handlers.iter().chain(&options.started).cloned().collect();
    let reach = reach::reach(&model, roots, Receivers::Types);
    let targets = devirt::devirtualize(&model, &reach);
    let live = dce::live(&model, roots, &targets);
    let live_reach = Reach {
        functions: live.functions.clone(),
        classes: live.classes.clone(),
        instantiated: live.instantiated.clone(),
        bindings: reach.bindings.clone(),
        reads_by_name: live.reads_by_name,
    };
    let mut mono = mono::monomorphize(&model, &live_reach, workers);
    let shapes = shapes_of(&model, &mut mono, &live.instantiated);
    let exports: BTreeSet<FunctionId> =
        roots.iter().filter_map(|(file, name)| model.function_of(model.export(*file, name)?)).collect();
    let inlining = inline::decide(&model, &live_reach, &targets, &exports);
    let escape = escape::analyze(&model, &live_reach, handlers, options, &mono, workers);
    let (purity, writers) = purity::purity_and_writers(&model, &live_reach, &targets, workers);
    let stale =
        stale::Stale::of(&model, &live_reach, &stale::Calls { targets: &targets, purity: &purity, writers: &writers });
    let integers = int_infer::infer(&model, &stale, workers);
    let chains = fusion::chains(&model, &live_reach, (&targets, &inlining), (&purity, &writers));
    let buffers = concat::buffers(&model, &live_reach);
    Analysis { model, reach, targets, live, mono, shapes, inlining, stale, integers, escape, purity, chains, buffers }
}

/// The shape of the object of `member`, when a literal of the same function made it and its binding never holds another
/// one.
fn made_here(
    model: &Model<'_>,
    shapes: &Shapes,
    (instance, member): (&mono::Instance, &uses::MemberUse),
) -> Option<shapes::ShapeId> {
    let (file, literal) = model.objects.get(&member.binding?)?;
    let rtc_swc::ast::Expr::Object(object) = literal else { return None };
    let own = &model.uses[instance.function].objects;
    own.iter().find(|(at, _, own)| at == file && own.span == object.span)?;
    let args = instance.env.iter().map(|(_, ty)| *ty).collect();
    shapes.literals.get(&(model::Node::new(*file, object.span), args)).copied()
}

/// The shapes of the classes and the object literals of every instantiation, with a place for each optional field
/// the program assigns.
fn shapes_of(model: &Model<'_>, mono: &mut mono::Mono, made: &BTreeSet<model::ClassId>) -> Shapes {
    let unset = unset_fields::unset_fields(model, made.iter().copied());
    let mut shapes = Shapes::default();
    shapes.unset = unset;
    for (class, env) in mono.classes.clone() {
        shapes.of_class(model, &mut mono.types, class, &env);
    }
    for instance in mono.instances.clone() {
        for (file, literal, object) in &model.uses[instance.function].objects {
            shapes.of_literal(model, &mut mono.types, (*file, literal, object), &instance.env);
        }
        for rest in &model.uses[instance.function].rests {
            shapes.of_rest(model, &mut mono.types, *rest, &instance.env);
        }
        for call in &model.uses[instance.function].calls {
            shapes.of_record(model, &mut mono.types, call, &instance.env);
            shapes.of_validated(model, &mut mono.types, call, &instance.env);
        }
    }
    for (file, literal, object) in model.binding_uses.values().flat_map(|u| &u.objects) {
        shapes.of_literal(model, &mut mono.types, (*file, literal, object), &Vec::new());
    }
    for instance in mono.instances.clone() {
        for member in &model.uses[instance.function].members {
            let Some(receiver) = member.receiver.filter(|_| member.kind == MemberUseKind::Written) else { continue };
            let receiver = subst::apply(&mut mono.types, receiver, &instance.env);
            let made = made_here(model, &shapes, (&instance, member));
            shapes.add_written(&mut mono.types, receiver, &member.name, made);
        }
    }
    shapes.names = shape_names::names(model, &mono.types, &shapes);
    shapes
}
