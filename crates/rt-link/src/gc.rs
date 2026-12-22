//! Which sections something reaches. The others are left out.

use std::collections::HashMap;

use rt_object::LittleEndian as LE;
use rt_object::elf;
use rt_object::read::elf::Rela;

use crate::Result;
use crate::eh_frame::Frames;
use crate::input::Section;
use crate::resolve::{Boundary, Definition, Program};

/// A section of an object.
type Id = (usize, usize);

/// Marks the live sections: the ones that start the program, the ones that ask to stay, and what they use.
pub(crate) fn mark(program: &mut Program<'_>, frames: &Frames) -> Result<()> {
    let mut by_name: HashMap<&[u8], Vec<Id>> = HashMap::new();
    let mut pending = Vec::new();
    for (object, file) in program.objects.iter().enumerate() {
        for (section, content) in file.sections.iter().enumerate() {
            if content.discarded || content.name == crate::eh_frame::NAME {
                continue;
            }
            by_name
                .entry(content.name)
                .or_default()
                .push((object, section));
            if is_root(content) {
                pending.push((object, section));
            }
        }
    }
    if let Some(start) = program.global(b"_start") {
        reach(start.definition, &by_name, &mut pending);
    }
    while let Some((object, section)) = pending.pop() {
        let content = &mut program.objects[object].sections[section];
        if content.live || content.discarded {
            continue;
        }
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
    by_name: &HashMap<&[u8], Vec<Id>>,
    pending: &mut Vec<Id>,
) -> Result<()> {
    let symbol = program.symbol(object, rela.r_sym(LE, false) as usize)?;
    reach(symbol.definition, by_name, pending);
    Ok(())
}

fn reach(definition: Definition<'_>, by_name: &HashMap<&[u8], Vec<Id>>, pending: &mut Vec<Id>) {
    match definition {
        Definition::Section {
            object, section, ..
        } => pending.push((object, section)),
        // The code that asks for the limits of a section uses all of it.
        Definition::Boundary(Boundary::Start(name) | Boundary::End(name)) => {
            pending.extend(by_name.get(name).into_iter().flatten());
        }
        _ => {}
    }
}
