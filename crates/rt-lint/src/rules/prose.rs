//! `lint::doc-prose`: the comments of the documentation with the signs of machine-written prose (062 FR-006).

use rtc_diag::{Code, Diagnostic};

use crate::module::Module;
use crate::rules::comments::piece;
use crate::words;

/// The words and the phrases that take the place of a fact, from the prose rules (`scripts/prose_signs.py`).
const SIGNS: &[&str] = &[
    "a testament to",
    "additionally",
    "at the heart of",
    "boasts",
    "crucial",
    "cutting-edge",
    "deeply rooted",
    "delve",
    "delves",
    "effortless",
    "effortlessly",
    "elevate",
    "empower",
    "empowers",
    "ever-evolving",
    "feel free to",
    "game-changer",
    "game-changing",
    "groundbreaking",
    "holistic",
    "in conclusion",
    "in summary",
    "in today's",
    "intricate",
    "it is important to note",
    "it is worth noting",
    "it's important to note",
    "it's worth noting",
    "leverage",
    "leverages",
    "leveraging",
    "meticulous",
    "meticulously",
    "multifaceted",
    "paradigm",
    "pivotal",
    "plays a key role",
    "plays a vital role",
    "revolutionary",
    "robust",
    "seamless",
    "seamlessly",
    "serves as",
    "stands as",
    "state-of-the-art",
    "synergy",
    "tapestry",
    "ultimately",
    "underscores",
    "unlock the",
    "unparalleled",
    "vibrant",
    "world-class",
];

/// The signs in the comments that start with `/**`.
pub fn check(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    let signs: Vec<Vec<(usize, &str)>> = SIGNS.iter().map(|sign| words::of_text(sign)).collect();
    for comment in module.comments.iter().filter(|comment| comment.block && comment.text.starts_with('*')) {
        let lower = comment.text.to_ascii_lowercase();
        let text = words::of_text(&lower);
        for sign in &signs {
            let is_sign = |window: &&[(usize, &str)]| window.iter().zip(sign).all(|(a, b)| a.1 == b.1);
            let Some(found) = text.windows(sign.len()).find(is_sign) else { continue };
            let (first, last) = (found[0], found[found.len() - 1]);
            let length = last.0 + last.1.len() - first.0;
            let words: Vec<&str> = found.iter().map(|(_, word)| *word).collect();
            let message = format!("`{}` says nothing about the declaration", words.join(" "));
            let span = piece(module, comment, first.0, length);
            out.push(Code::LintDocProse.diagnostic(message).at(span, "say what it does"));
        }
    }
}
