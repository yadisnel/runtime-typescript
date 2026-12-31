//! What the relocations need from the linker: entries of the GOT and of the PLT, and relocations for the program to apply
//! when it starts.

use std::collections::BTreeSet;

use rt_fast_hash::Map;
use rt_object::LittleEndian as LE;
use rt_object::elf;
use rt_object::read::elf::Rela;

use crate::machine::Change;
use crate::parallel;
use crate::relocation::{Place, RelocationKind, RelocationKindInfo, RelocationSize, Target};
use crate::resolve::{Definition, Program, Symbol, SymbolId};
use crate::{Error, Result, text};

/// What an entry of the GOT holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum GotValue {
    /// The address of the symbol.
    Address,
    /// The distance from the thread pointer to the symbol.
    ThreadOffset,
}

/// A word with an address that the program completes when it starts.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Word {
    pub(crate) object: usize,
    pub(crate) section: usize,
    pub(crate) offset: u64,
    pub(crate) symbol: SymbolId,
    pub(crate) addend: i64,
}

/// What the relocations need.
#[derive(Debug, Default)]
pub(crate) struct Needs {
    /// The entries of the GOT, in order.
    pub(crate) got: Vec<(SymbolId, GotValue)>,
    pub(crate) got_index: Map<(SymbolId, GotValue), usize>,
    /// The functions of shared libraries that are called, in the order of the PLT.
    pub(crate) plt: Vec<usize>,
    pub(crate) plt_index: Map<usize, usize>,
    pub(crate) words: Vec<Word>,
    /// The symbols of shared libraries.
    pub(crate) imports: BTreeSet<usize>,
}

impl Needs {
    /// Adds what the next object needs.
    fn extend(&mut self, other: Self) {
        for (symbol, value) in other.got {
            self.got(symbol, value);
        }
        for global in other.plt {
            self.plt(global);
        }
        self.words.extend(other.words);
        self.imports.extend(other.imports);
    }

    fn got(&mut self, symbol: SymbolId, value: GotValue) {
        let next = self.got.len();
        self.got_index.entry((symbol, value)).or_insert_with(|| {
            self.got.push((symbol, value));
            next
        });
    }

    fn plt(&mut self, global: usize) {
        self.got(SymbolId::Global(global), GotValue::Address);
        let next = self.plt.len();
        self.plt_index.entry(global).or_insert_with(|| {
            self.plt.push(global);
            next
        });
    }

    fn import(&mut self, symbol: &Symbol<'_>) {
        if let (Definition::Shared { .. }, SymbolId::Global(global)) =
            (symbol.definition, symbol.id)
        {
            self.imports.insert(global);
        }
    }
}

/// How a relocation is written.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Plan<'data> {
    pub(crate) info: RelocationKindInfo,
    pub(crate) change: Option<Change>,
    pub(crate) symbol: Symbol<'data>,
}

/// Decides how a relocation of a section of the program is written. It only depends on the inputs, so the scan and the
/// write agree.
pub(crate) fn plan<'data>(
    program: &Program<'data>,
    object: usize,
    section: usize,
    rela: &Rela,
) -> Result<Plan<'data>> {
    let file = &program.objects[object];
    let content = &file.sections[section];
    let r_type = rela.r_type(LE, false);
    let info = program.machine.relocation(r_type).ok_or_else(|| {
        let place = text(content.name);
        Error::of(
            &file.name,
            format!("the relocation {} of {place} is not supported", r_type.0),
        )
    })?;
    let symbol = program.symbol(object, rela.r_sym(LE, false) as usize)?;
    if !content.is(elf::SHF_EXECINSTR) {
        return Ok(Plan {
            info,
            change: None,
            symbol,
        });
    }
    let target = Target {
        interposable: matches!(symbol.definition, Definition::Shared { .. }),
        absolute: is_absolute(symbol.definition),
    };
    let place = Place {
        r_type,
        section: content.data,
        offset: usize::try_from(rela.r_offset.get(LE)).unwrap_or(usize::MAX),
        addend: rela.r_addend.get(LE),
    };
    Ok(match program.machine.relax(&place, target) {
        Some(relaxation) => Plan {
            info: relaxation.rel_info,
            change: Some(relaxation.kind),
            symbol,
        },
        None => Plan {
            info,
            change: None,
            symbol,
        },
    })
}

/// The value does not move with the executable.
pub(crate) fn is_absolute(definition: Definition<'_>) -> bool {
    matches!(definition, Definition::Undefined | Definition::Absolute(_))
}

pub(crate) fn scan(program: &Program<'_>, threads: usize) -> Result<Needs> {
    let mut needs = Needs::default();
    let mut problems = BTreeSet::new();
    let objects = (0..program.objects.len()).collect();
    for found in parallel::each(threads, objects, |object| scan_object(program, object)) {
        let (found, of_object) = found?;
        needs.extend(found);
        problems.extend(of_object);
    }
    if problems.is_empty() {
        return Ok(needs);
    }
    Err(Error::new(Vec::from_iter(problems).join("\n")))
}

/// What an object needs, and its problems.
fn scan_object(program: &Program<'_>, object: usize) -> Result<(Needs, BTreeSet<String>)> {
    let mut needs = Needs::default();
    let mut problems = BTreeSet::new();
    let file = &program.objects[object];
    for (section, content) in file.sections.iter().enumerate() {
        if !content.live || !content.is_alloc() || content.name == crate::eh_frame::NAME {
            continue;
        }
        let mut skip = false;
        for rela in content.relas.iter() {
            if std::mem::take(&mut skip) {
                continue;
            }
            let plan = plan(program, object, section, &rela)?;
            skip = plan.change.is_some_and(Change::skips_next_relocation);
            if let Err(problem) = needs.add(program, (object, section), &rela, &plan)? {
                let name = program.name(plan.symbol.id);
                problems.insert(format!("{}: {name} {problem}", file.name));
            }
        }
    }
    Ok((needs, problems))
}

type Checked = std::result::Result<(), String>;

impl Needs {
    fn add(
        &mut self,
        program: &Program<'_>,
        (object, section): (usize, usize),
        rela: &Rela,
        plan: &Plan<'_>,
    ) -> Result<Checked> {
        let symbol = &plan.symbol;
        let index = rela.r_sym(LE, false) as usize;
        if symbol.definition == Definition::Undefined && index != 0 {
            let reference = program.objects[object].symbol(index)?;
            if reference.st_bind() != elf::STB_WEAK {
                return Ok(Err("is not defined".into()));
            }
        }
        let shared = matches!(symbol.definition, Definition::Shared { .. });
        if symbol.sym.st_type() == elf::STT_GNU_IFUNC && !shared {
            return Ok(Err("is an indirect function, which is not supported".into()));
        }
        let content = &program.objects[object].sections[section];
        let used = || {
            Err(format!(
                "is used in {} by code that is not position-independent",
                text(content.name)
            ))
        };
        match plan.info.kind {
            RelocationKind::Absolute if is_absolute(symbol.definition) => {}
            RelocationKind::Absolute => {
                if plan.info.size != RelocationSize::ByteSize(8) || !content.is(elf::SHF_WRITE) {
                    return Ok(used());
                }
                self.words.push(Word {
                    object,
                    section,
                    offset: rela.r_offset.get(LE),
                    symbol: symbol.id,
                    addend: rela.r_addend.get(LE),
                });
            }
            RelocationKind::PltRelative if shared => {
                if let SymbolId::Global(global) = symbol.id {
                    self.plt(global);
                }
            }
            RelocationKind::Got | RelocationKind::GotRelative => {
                self.got(symbol.id, GotValue::Address);
            }
            RelocationKind::GotTpOff | RelocationKind::GotTpOffGot => {
                self.got(symbol.id, GotValue::ThreadOffset);
            }
            RelocationKind::TlsGd
            | RelocationKind::TlsLd
            | RelocationKind::TlsDesc
            | RelocationKind::TlsDescGot
            | RelocationKind::TlsDescCall
            | RelocationKind::DtpOff => {
                return Ok(Err(
                    "is a thread variable used by an unknown sequence of code".into(),
                ));
            }
            RelocationKind::Relative
            | RelocationKind::PltRelative
            | RelocationKind::AbsoluteLowPart
            | RelocationKind::SymbolSize
            | RelocationKind::TpOff
                if shared =>
            {
                return Ok(used());
            }
            RelocationKind::Relative
            | RelocationKind::PltRelative
            | RelocationKind::AbsoluteLowPart
            | RelocationKind::SymbolSize
            | RelocationKind::TpOff
            | RelocationKind::None => {}
        }
        self.import(symbol);
        Ok(Ok(()))
    }
}
