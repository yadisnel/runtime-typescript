//! The glyphs that a text may show: those of its characters, and the ones that the font puts in their place.

use std::collections::{BTreeMap, BTreeSet};

use crate::data::{Data, Work};

/// With all the glyphs of `needs` in a text, the ones of `gives` may be shown.
pub(crate) struct Rule {
    pub needs: Vec<u16>,
    pub gives: Vec<u16>,
}

/// Everything that `rules` reach from `glyphs`, and the glyph of the characters that are missing.
pub(crate) fn reached(glyphs: impl Iterator<Item = u16>, rules: &[Rule]) -> BTreeSet<u16> {
    let mut waiting: Vec<u16> = glyphs.chain([0]).collect();
    let mut missing: Vec<usize> = rules.iter().map(|rule| rule.needs.len()).collect();
    let mut waits_for: BTreeMap<u16, Vec<usize>> = BTreeMap::new();
    for (place, rule) in rules.iter().enumerate() {
        if rule.needs.is_empty() {
            waiting.extend(&rule.gives);
        }
        for glyph in &rule.needs {
            waits_for.entry(*glyph).or_default().push(place);
        }
    }
    let mut kept = BTreeSet::new();
    while let Some(glyph) = waiting.pop() {
        if !kept.insert(glyph) {
            continue;
        }
        for place in waits_for.get(&glyph).into_iter().flatten() {
            missing[*place] -= 1;
            if missing[*place] == 0 {
                waiting.extend(&rules[*place].gives);
            }
        }
    }
    kept
}

/// The substitutions of `GSUB`, of every feature: a style sheet may turn any of them on. Those that depend on what is
/// around do theirs with other lookups of the same list, so they add nothing.
pub(crate) fn substitutions(table: Data<'_>) -> Option<Vec<Rule>> {
    let (mut rules, mut work) = (Vec::new(), Work::new());
    let Some(lookups) = table.follow(8) else { return Some(rules) };
    for place in 0..lookups.index(0)? {
        let lookup = lookups.follow(2 + 2 * place)?;
        let kind = lookup.u16(0)?;
        work.take(0)?;
        for place in 0..lookup.index(4)? {
            let part = lookup.follow(6 + 2 * place)?;
            if kind == 7 {
                substitution(part.u16(2)?, part.from(part.long(4)?)?, &mut rules, &mut work)?;
            } else {
                substitution(kind, part, &mut rules, &mut work)?;
            }
        }
    }
    Some(rules)
}

fn substitution(kind: u16, part: Data<'_>, rules: &mut Vec<Rule>, work: &mut Work) -> Option<()> {
    work.take(0)?;
    if !matches!(kind, 1..=4 | 8) {
        return Some(());
    }
    let covered = coverage(part.follow(2)?)?;
    // A rule of its own for each glyph, with its two lists.
    work.take(size_of::<Rule>() * covered.len())?;
    let mut add = |glyph: u16, gives: Vec<u16>| rules.push(Rule { needs: vec![glyph], gives });
    match (kind, part.u16(0)?) {
        (1, 1) => {
            let delta = part.u16(4)?;
            for glyph in &covered {
                add(*glyph, vec![glyph.wrapping_add(delta)]);
            }
        }
        (1, _) => {
            let others = part.list(6, part.index(4)?)?;
            covered.iter().zip(others).for_each(|(glyph, other)| add(*glyph, vec![other]));
        }
        (2 | 3, _) => {
            for (glyph, place) in covered.iter().zip(0..part.index(4)?) {
                let sequence = part.follow(6 + 2 * place)?;
                let given = sequence.list(2, sequence.index(0)?)?;
                work.take(2 * given.len())?;
                add(*glyph, given);
            }
        }
        (4, _) => {
            for (glyph, place) in covered.iter().zip(0..part.index(4)?) {
                ligatures(*glyph, part.follow(6 + 2 * place)?, rules, work)?;
            }
        }
        _ => {
            let ahead = 6 + 2 * part.index(4)?;
            let own = ahead + 2 + 2 * part.index(ahead)?;
            let others = part.list(own + 2, part.index(own)?)?;
            covered.iter().zip(others).for_each(|(glyph, other)| add(*glyph, vec![other]));
        }
    }
    Some(())
}

fn ligatures(first: u16, set: Data<'_>, rules: &mut Vec<Rule>, work: &mut Work) -> Option<()> {
    for place in 0..set.index(0)? {
        let ligature = set.follow(2 + 2 * place)?;
        let mut needs = ligature.list(4, ligature.index(2)?.checked_sub(1)?)?;
        work.take(size_of::<Rule>() + 2 * needs.len())?;
        needs.push(first);
        rules.push(Rule { needs, gives: vec![ligature.u16(0)?] });
    }
    Some(())
}

/// The glyphs of a coverage, in its order.
pub(crate) fn coverage(table: Data<'_>) -> Option<Vec<u16>> {
    let count = table.index(2)?;
    if table.u16(0)? == 1 {
        return table.list(4, count);
    }
    let mut glyphs = Vec::new();
    for place in 0..count {
        let at = 4 + 6 * place;
        let first = table.u16(at)?;
        // The ranges are in order, so a broken table does not give the same glyphs again and again.
        if glyphs.last().is_some_and(|last| first <= *last) {
            return None;
        }
        glyphs.extend(first..=table.u16(at + 2)?);
    }
    Some(glyphs)
}

#[cfg(test)]
mod tests {
    use super::{Rule, reached};

    #[test]
    fn a_rule_waits_for_all_that_it_needs() {
        let rule = |needs: &[u16], gives: &[u16]| Rule { needs: needs.to_vec(), gives: gives.to_vec() };
        let rules = [rule(&[1, 1, 2], &[3]), rule(&[3], &[4, 1]), rule(&[5], &[6]), rule(&[], &[7])];
        let kept = |glyphs: &[u16]| reached(glyphs.iter().copied(), &rules).into_iter().collect::<Vec<_>>();
        assert_eq!(kept(&[1]), [0, 1, 7]);
        assert_eq!(kept(&[2, 1]), [0, 1, 2, 3, 4, 7]);
        assert_eq!(kept(&[5]), [0, 5, 6, 7]);
    }

    #[test]
    fn a_chain_of_every_glyph_is_followed_at_once() {
        let rules: Vec<Rule> = (1..u16::MAX).map(|glyph| Rule { needs: vec![glyph], gives: vec![glyph + 1] }).collect();
        assert_eq!(reached([1].into_iter(), &rules).len(), usize::from(u16::MAX) + 1);
    }
}
