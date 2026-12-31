//! Which sections something reaches. The others are left out.

use rt_fast_hash::Map;
use rt_object::LittleEndian as LE;
use rt_object::elf;
use rt_object::read::elf::Rela;

use crate::Result;
use crate::eh_frame::Frames;
use crate::input::Section;
use crate::resolve::{Boundary, Definition, Program};

/// A section of an object.
type Id = (usize, usize);

/// The sections to look at.
struct Pending {
    sections: Vec<Id>,
    /// For each object, the ones of its sections that were ever here.
    seen: Vec<Vec<bool>>,
}

impl Pending {
    fn push(&mut self, (object, section): Id) {
        if !std::mem::replace(&mut self.seen[object][section], true) {
            self.sections.push((object, section));
        }
    }
}

/// Marks the live sections: the ones that start the program, the ones that ask to stay, and what they use.
pub(crate) fn mark(program: &mut Program<'_>, frames: &Frames) -> Result<()> {
    // The names that some code asks for the limits of.
    let limits = program
        .globals
        .iter()
        .filter_map(|global| match global.definition {
            Definition::Boundary(Boundary::Start(name) | Boundary::End(name)) => {
                Some((name, Vec::new()))
            }
            _ => None,
        });
    let mut by_name: Map<&[u8], Vec<Id>> = limits.collect();
    let mut pending = Pending {
        sections: Vec::new(),
        seen: Vec::with_capacity(program.objects.len()),
    };
    for (object, file) in program.objects.iter().enumerate() {
        // The discarded ones are never looked at.
        let discarded = file.sections.iter().map(|section| section.discarded);
        pending.seen.push(discarded.collect());
        for (section, content) in file.sections.iter().enumerate() {
            if content.discarded || content.name == crate::eh_frame::NAME {
                continue;
            }
            if let Some(sections) = by_name.get_mut(content.name) {
                sections.push((object, section));
            }
            if is_root(content) {
                pending.push((object, section));
            }
        }
    }
    if let Some(start) = program.global(b"_start") {
        reach(start.definition, &by_name, &mut pending);
    }
    while let Some((object, section)) = pending.sections.pop() {
        let content = &mut program.objects[object].sections[section];
        content.live = true;
        // The debugging information talks about everything and needs nothing.
        if !content.is_alloc() {
            continue;
        }
        let relas = content.relas;
        for rela in relas.iter() {
            follow(program, object, &rela, &by_name, &mut pending)?;
        }
        for &fde in frames
            .by_section
            .get(&(object, section))
            .into_iter()
            .flatten()
        {
            let fde = &frames.fdes[fde];
            for rela in fde.entry.relas.iter().chain(&frames.cies[fde.cie].relas) {
                follow(program, object, rela, &by_name, &mut pending)?;
            }
        }
    }
    Ok(())
}

fn is_root(section: &Section<'_>) -> bool {
    !section.is_alloc()
        || section.is(elf::SHF_GNU_RETAIN)
        || matches!(
            section.sh_type,
            elf::SHT_INIT_ARRAY | elf::SHT_FINI_ARRAY | elf::SHT_PREINIT_ARRAY | elf::SHT_NOTE
        )
        || matches!(section.name, b".init" | b".fini")
}

fn follow(
    program: &Program<'_>,
    object: usize,
    rela: &Rela,
    by_name: &Map<&[u8], Vec<Id>>,
    pending: &mut Pending,
) -> Result<()> {
    let target = program.target(object, rela.r_sym(LE, false) as usize)?;
    reach(target, by_name, pending);
    Ok(())
}

fn reach(definition: Definition<'_>, by_name: &Map<&[u8], Vec<Id>>, pending: &mut Pending) {
    match definition {
        Definition::Section {
            object, section, ..
        } => pending.push((object, section)),
        // The code that asks for the limits of a section uses all of it.
        Definition::Boundary(Boundary::Start(name) | Boundary::End(name)) => {
            for &id in by_name.get(name).into_iter().flatten() {
                pending.push(id);
            }
        }
        _ => {}
    }
}
