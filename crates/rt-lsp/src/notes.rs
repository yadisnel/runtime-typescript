//! What the compiler decides about the variables of a project (008), for whoever looks at one.

use std::collections::HashMap;

use rt_project::analysis::Analysis;
use rtc_analysis::explain::{allocations, integer};
use rtc_analysis::parallel::Here;
use rtc_analysis::{Options, analyze};
use rtc_syntax::parse::FIRST;

use crate::names::Place;
use crate::outline::Declaration;

/// The decisions, by the place of what they are about.
#[derive(Debug, Default)]
pub struct Notes {
    /// How a `number` that takes only integers is held, by the source of its declaration and where its name starts.
    integers: HashMap<(usize, u32), &'static str>,
    /// The sentence about each allocation, by the source and the end of what allocates.
    allocations: HashMap<(usize, u32), Vec<(Place, String)>>,
}

impl Notes {
    /// Those of a project without errors.
    #[must_use]
    pub fn of(analysis: &Analysis) -> Self {
        let program = &analysis.checked.program;
        let facts = analyze(program, &Options::default(), &Here);
        let mut notes = Self::default();
        for (symbol, proof) in &facts.integers {
            let symbol = &program.symbols[*symbol];
            if let Some(source) = analysis.typed.get(symbol.file) {
                notes.integers.insert((*source, symbol.decl.lo.0.saturating_sub(FIRST)), integer(*proof));
            }
        }
        for (node, what, lives) in allocations(&facts) {
            let Some(source) = analysis.typed.get(node.file) else { continue };
            let place =
                Place { source: *source, start: node.lo.saturating_sub(FIRST), end: node.hi.saturating_sub(FIRST) };
            notes.allocations.entry((*source, place.end)).or_default().push((place, format!("Its {what} is {lives}.")));
        }
        notes
    }

    /// The sentence about a variable.
    #[must_use]
    pub fn of_variable(&self, declaration: &Declaration) -> Option<String> {
        let Declaration { place, whole, .. } = declaration;
        if let Some(said) = self.integers.get(&(place.source, place.start)) {
            return Some(format!("It is {said}."));
        }
        // What the variable starts with is the last of its declaration, before the semicolon.
        let ends = [whole.end, whole.end.saturating_sub(1)];
        let of_end = |end: u32| self.allocations.get(&(place.source, end)).into_iter().flatten();
        let inside = ends.into_iter().flat_map(of_end).filter(|(at, _)| at.start >= place.end);
        inside.min_by_key(|(at, _)| at.start).map(|(_, said)| said.clone())
    }
}
