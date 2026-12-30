//! The text of a module (052 FR-002): what it declares, its constants, its bindings and the metadata of its code.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;

use rtc_codegen_common::backend::CodegenError;
use rtc_codegen_common::data::ALIGN;
use rtc_codegen_common::layout::{ShapeLayout, ValueLayout};
use rtc_codegen_common::names::symbol;
use rtc_ir::{Module, Signature, Span, Type};

use crate::text::{Ty, data, global};

/// The words of a result that travel in registers; a larger one goes through a buffer of the caller.
const RESULT_REGISTERS: usize = 2;
/// The first number that the metadata of the code may take: the ones before are of [`METADATA`].
const FIRST_METADATA: u32 = 32;
/// The weights of the branch to a block that hardly ever runs, when that block is the first of the two.
pub(crate) const RARE: &str = "!prof !5";
/// What a load of a table that never changes says.
pub(crate) const INVARIANT: &str = "!invariant.load !6";

/// The metadata that every module has. The line of each location is not a line: it is the number of the place in
/// [`Places`], which `lines` reads back from the machine code.
const METADATA: &str = r#"
!llvm.dbg.cu = !{!0}
!0 = distinct !DICompileUnit(language: DW_LANG_C11, file: !1, producer: "rt", isOptimized: true, runtimeVersion: 0, emissionKind: LineTablesOnly)
!1 = !DIFile(filename: "rt", directory: "/")
!2 = !{i32 7, !"Dwarf Version", i32 4}
!3 = !{i32 2, !"Debug Info Version", i32 3}
!4 = !{i32 8, !"PIC Level", i32 2}
!17 = !{i32 7, !"PIE Level", i32 2}
!5 = !{!"branch_weights", i32 1, i32 4000}
!6 = !{}
!7 = !DISubroutineType(types: !6)
!8 = !{!"memory of rt"}
!9 = !{!"header", !8, i64 0}
!10 = !{!"length", !8, i64 0}
!11 = !{!"elements", !8, i64 0}
!12 = !{!"element", !8, i64 0}
!13 = !{!"field", !8, i64 0}
!14 = !{!"binding", !8, i64 0}
!15 = !{!"frame", !8, i64 0}
!16 = !{!"promise", !8, i64 0}
!19 = !{!9, !9, i64 0}
!20 = !{!10, !10, i64 0}
!21 = !{!11, !11, i64 0}
!22 = !{!12, !12, i64 0}
!23 = !{!13, !13, i64 0}
!24 = !{!14, !14, i64 0}
!25 = !{!15, !15, i64 0}
!26 = !{!16, !16, i64 0}
"#;

/// The settings of a module; the last one says that it goes to an executable, whose bindings are at a distance that the
/// linker knows.
const LOADED: &str = "!llvm.module.flags = !{!2, !3, !4}\n";
const EXECUTABLE: &str = "!llvm.module.flags = !{!2, !3, !4, !17}\n";

/// What a place of memory is. LLVM knows by it that two places of different kinds are never the same, which it cannot see
/// from their addresses: the length of an array stays while its elements change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(crate) enum Memory {
    /// The first word of an object.
    Header = 19,
    /// The length and the capacity of an array.
    Length = 20,
    /// The address of the elements of an array.
    Elements = 21,
    /// An element of an array.
    Element = 22,
    /// A field of an object, or the address of its vtable: one place of a frame holds objects with vtable and without it.
    Field = 23,
    /// A binding of a module.
    Binding = 24,
    /// A buffer of a frame.
    Frame = 25,
    /// What a promise has.
    Promise = 26,
}

/// The attributes of every function: what `perf` and the traces read, and the pages of a large frame touched one by one, so
/// that an overflow cannot jump over the guard page of the stack (005 FR-018). A call in the last place stays a call, or its
/// function would not be in the traces.
const ATTRIBUTES: &str =
    "uwtable(sync) \"frame-pointer\"=\"all\" \"probe-stack\"=\"inline-asm\" \"disable-tail-calls\"=\"true\"";

/// A place of the source in the numbering of the whole program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Place {
    /// The number of the function in its module.
    pub function: u32,
    /// Where it is.
    pub span: Span,
}

/// The places of the code of a module, by their number after `first`.
#[derive(Clone, Debug, Default)]
pub(crate) struct Places {
    pub first: u32,
    pub all: Vec<Place>,
}

/// The types that the machine gives a function.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Machine {
    pub params: Vec<Ty>,
    pub results: Vec<Ty>,
}

impl Machine {
    pub fn result(&self) -> String {
        match self.results.as_slice() {
            [] => "void".to_owned(),
            [one] => one.name().to_owned(),
            several => format!("{{ {} }}", several.iter().map(|ty| ty.name()).collect::<Vec<_>>().join(", ")),
        }
    }

    pub fn params(&self) -> String {
        self.params.iter().map(|ty| ty.param()).collect::<Vec<_>>().join(", ")
    }
}

/// A module on its way to the text of LLVM IR.
pub(crate) struct ModuleCx<'m> {
    pub ir: &'m Module,
    /// The layout of each shape.
    pub shapes: Vec<ShapeLayout>,
    pub places: Places,
    is_loaded: bool,
    /// The names of the functions of the module.
    own: HashSet<&'m str>,
    /// What another module or the runtime has, by its symbol.
    declared: BTreeMap<String, String>,
    /// The number of each constant object, by its bytes, and their text.
    constants: HashMap<Vec<u8>, usize>,
    /// The definitions, in their order.
    out: String,
    metadata: String,
    next_metadata: u32,
    /// The metadata of each place of the function in hand.
    locations: HashMap<Span, u32>,
}

/// The machine signature of `signature`; `env` adds the environment of a closure before the parameters.
pub(crate) fn machine(module: &Module, signature: &Signature, env: bool) -> Machine {
    let scalars = |ty: &Type| ValueLayout::of(module, ty).parts.into_iter().map(|part| Ty::of(part.scalar));
    let mut results: Vec<Ty> = scalars(&signature.ret).collect();
    let mut params = Vec::new();
    if results.len() > RESULT_REGISTERS {
        results.clear();
        params.push(Ty::I64);
    }
    if env {
        params.push(Ty::I64);
    }
    params.extend(signature.params.iter().flat_map(scalars));
    Machine { params, results }
}

impl<'m> ModuleCx<'m> {
    /// The module `ir`, whose places have the numbers from `first` on. `is_loaded` is that of the back end.
    pub fn new(ir: &'m Module, first: u32, is_loaded: bool) -> Self {
        let personality = ("rt_personality".to_owned(), "declare dso_local i32 @\"rt_personality\"(...)\n".to_owned());
        let shapes = (0..).zip(&ir.shapes).map(|(id, _)| ShapeLayout::of(ir, id)).collect();
        Self {
            ir,
            shapes,
            places: Places { first, all: Vec::new() },
            is_loaded,
            own: ir.functions.iter().map(|function| &*function.name).collect(),
            declared: BTreeMap::from([personality]),
            constants: HashMap::new(),
            out: String::new(),
            metadata: String::new(),
            next_metadata: FIRST_METADATA,
            locations: HashMap::new(),
        }
    }

    /// Whether a result of type `ty` goes through a buffer.
    pub fn returns_in_memory(&self, ty: &Type) -> bool {
        ValueLayout::of(self.ir, ty).parts.len() > RESULT_REGISTERS
    }

    /// The name of the function `name` of the module or of another one, with its machine signature.
    pub fn function(&mut self, name: &str) -> Result<(String, Machine), CodegenError> {
        let signature = self.ir.signature_of(name);
        let signature = signature.ok_or_else(|| CodegenError::new(name, "the function is not declared"))?;
        let machine = machine(self.ir, &signature, false);
        let written = if self.own.contains(name) { global(&symbol(name)) } else { self.declare(name, &machine, "") };
        Ok((written, machine))
    }

    /// The name of a function of another object with this signature.
    pub fn declare(&mut self, name: &str, machine: &Machine, attributes: &str) -> String {
        let written = global(&symbol(name));
        let text = || {
            let (result, params) = (machine.result(), machine.params());
            format!("declare dso_local {result} {written}({params}) {attributes}\n")
        };
        self.declared.entry(symbol(name)).or_insert_with(text);
        written
    }

    /// The name of a function of LLVM itself, which `text` declares.
    pub fn intrinsic(&mut self, name: &str, text: impl FnOnce() -> String) -> String {
        self.declared.entry(name.to_owned()).or_insert_with(|| format!("declare {}\n", text()));
        format!("@{name}")
    }

    /// The name of data of the program object, which never changes.
    pub fn import(&mut self, name: &str) -> String {
        let written = global(name);
        self.declared
            .entry(name.to_owned())
            .or_insert_with(|| format!("{written} = external dso_local constant i64, align 8\n"));
        written
    }

    /// The name of a module binding, of which each core has its own. Another object may have it, so its address comes from
    /// the linker.
    pub fn binding(&mut self, id: u32) -> String {
        let binding = &self.ir.globals[id as usize];
        let written = global(&binding.name);
        if binding.external {
            self.declared
                .entry(binding.name.clone())
                .or_insert_with(|| format!("{written} = external thread_local global i64, align 8\n"));
        }
        written
    }

    /// The name of a constant object with these bytes.
    pub fn constant(&mut self, image: &[u8]) -> String {
        let next = self.constants.len();
        let id = *self.constants.entry(image.to_vec()).or_insert(next);
        let written = global(&format!("{}#{id}", self.ir.name));
        if id == next {
            let contents = data(image, Vec::new());
            let _ = writeln!(self.out, "{written} = internal unnamed_addr constant {contents}, align {ALIGN}");
        }
        written
    }

    fn metadata(&mut self, text: &str) -> u32 {
        let id = self.next_metadata;
        self.next_metadata += 1;
        let _ = writeln!(self.metadata, "!{id} = {text}");
        id
    }

    /// Starts the function `name`, the number `function` of its module and declared at `span`, and gives the metadata of its
    /// scope.
    pub fn scope(&mut self, name: &str, function: u32, span: Span) -> u32 {
        self.locations.clear();
        let mut quoted = global(name);
        quoted.remove(0);
        // The code before that of the first instruction is of the line of the scope.
        let line = self.place(function, span);
        self.metadata(&format!(
            "distinct !DISubprogram(name: {quoted}, scope: !1, file: !1, line: {line}, scopeLine: {line}, type: !7, spFlags: DISPFlagDefinition | \
             DISPFlagOptimized, unit: !0)"
        ))
    }

    /// The number of a new place.
    fn place(&mut self, function: u32, span: Span) -> u32 {
        let line = self.places.first + u32::try_from(self.places.all.len()).unwrap_or(u32::MAX >> 1);
        self.places.all.push(Place { function, span });
        line
    }

    /// The metadata of the place `span` of the function `function`, whose scope is `scope`.
    pub fn location(&mut self, function: u32, scope: u32, span: Span) -> u32 {
        if let Some(id) = self.locations.get(&span) {
            return *id;
        }
        let line = self.place(function, span);
        let id = self.metadata(&format!("!DILocation(line: {line}, scope: !{scope})"));
        self.locations.insert(span, id);
        id
    }

    /// Adds the text of a definition.
    pub fn define(&mut self, text: &str) {
        self.out.push_str(text);
    }

    /// The text of the module, for the processor `cpu` with `features`, and its places.
    pub fn finish(mut self, (cpu, features): (&str, &str)) -> (String, Places) {
        for global_binding in self.ir.globals.iter().filter(|binding| !binding.external) {
            let layout = ValueLayout::of(self.ir, &global_binding.ty);
            let (name, size, align) = (global(&global_binding.name), layout.size, layout.align.max(1));
            let _ = writeln!(self.out, "{name} = thread_local global [{size} x i8] zeroinitializer, align {align}");
        }
        let declared: String = self.declared.into_values().collect();
        let attributes = attributes(cpu, features);
        let flags = if self.is_loaded { LOADED } else { EXECUTABLE };
        (format!("{declared}{}{attributes}{flags}{METADATA}{}", self.out, self.metadata), self.places)
    }
}

/// The group of attributes `#0`, which every function has.
pub(crate) fn attributes(cpu: &str, features: &str) -> String {
    let features = if features.is_empty() { String::new() } else { format!(" \"target-features\"=\"{features}\"") };
    format!("attributes #0 = {{ {ATTRIBUTES} \"target-cpu\"=\"{cpu}\"{features} }}\n")
}

/// How many places the code of a module can have.
pub(crate) fn most_places(module: &Module) -> u32 {
    let of = |function: &rtc_ir::Function| 2 + function.blocks.iter().map(|block| block.insts.len()).sum::<usize>();
    u32::try_from(module.functions.iter().map(of).sum::<usize>()).unwrap_or(u32::MAX)
}
