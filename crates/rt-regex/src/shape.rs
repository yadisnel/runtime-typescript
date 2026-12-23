//! The tree of a pattern without its groups, for a matcher that is an automaton (025 FR-003).

use core::ops::RangeInclusive;

use crate::api::{Error, Flags};
use crate::codepointset::{CODE_POINT_MAX, CodePointSet};
use crate::ir::{AnchorType, Node};
use crate::parse;
use crate::unicode::add_icase_code_points;

/// A part of a pattern, in which the flags are already applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shape {
    /// One character of these ranges, which are in order.
    Chars(Vec<RangeInclusive<u32>>),
    /// One part after another; none of them is the empty text.
    Cat(Vec<Shape>),
    /// The first alternative with which the whole pattern matches.
    Alt(Vec<Shape>),
    /// A part some times. A turn over the minimum that reads nothing is refused, as in ECMAScript.
    Repeat {
        body: Box<Shape>,
        min: usize,
        /// None when it has no limit.
        max: Option<usize>,
        greedy: bool,
    },
    /// A condition of a place of the text.
    Assertion(Assertion),
}

/// A condition of a place of the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Assertion {
    TextStart,
    TextEnd,
    LineStart,
    LineEnd,
    /// `\b`, or `\B` when it is inverted.
    Word {
        inverted: bool,
        /// Whether the characters that fold to one of `\w` are also of a word: the flags `i` and `u`.
        folded: bool,
    },
}

/// The tree of a pattern; none when it has a lookaround or a reference to a group, which an automaton cannot match.
///
/// ```rust
/// use rt_regex::{Flags, shape};
/// let tree = |p: &str| shape(p.chars().map(u32::from), Flags::default()).unwrap();
/// assert!(tree("(a|b)+").is_some());
/// assert_eq!(tree(r"(a)\1"), None);
/// ```
pub fn shape<I, F>(pattern: I, flags: F) -> Result<Option<Shape>, Error>
where
    I: Iterator<Item = u32> + Clone,
    F: Into<Flags>,
{
    Ok(of(&parse::try_parse(pattern, flags.into())?.node))
}

fn of(node: &Node) -> Option<Shape> {
    Some(match node {
        Node::Empty | Node::Goal => Shape::Cat(Vec::new()),
        Node::Char { c } => Shape::Chars(vec![*c..=*c]),
        Node::CharSet(chars) => {
            let mut set = CodePointSet::new();
            chars.iter().for_each(|c| set.add_one(*c));
            ranges(&set)
        }
        Node::Bracket(contents) if contents.invert => ranges(&contents.cps.inverted()),
        Node::Bracket(contents) => ranges(&contents.cps),
        Node::MatchAny => Shape::Chars(vec![0..=CODE_POINT_MAX]),
        Node::MatchAnyExceptLineTerminator => Shape::Chars(vec![
            0..=0x09,
            0x0B..=0x0C,
            0x0E..=0x2027,
            0x202A..=CODE_POINT_MAX,
        ]),
        Node::Cat(nodes) => Shape::Cat(nodes.iter().map(of).collect::<Option<_>>()?),
        Node::Alt(left, right) => Shape::Alt(vec![of(left)?, of(right)?]),
        Node::CaptureGroup { contents, .. } => of(contents)?,
        Node::Loop { loopee, quant, .. } | Node::Loop1CharBody { loopee, quant } => Shape::Repeat {
            body: Box::new(of(loopee)?),
            min: quant.min,
            max: quant.max,
            greedy: quant.greedy,
        },
        Node::StringSet {
            alternatives,
            icase,
        } => Shape::Alt(
            alternatives
                .iter()
                .map(|text| string(text, *icase))
                .collect(),
        ),
        Node::Anchor {
            anchor_type,
            multiline,
        } => Shape::Assertion(match (anchor_type, multiline) {
            (AnchorType::StartOfLine, false) => Assertion::TextStart,
            (AnchorType::StartOfLine, true) => Assertion::LineStart,
            (AnchorType::EndOfLine, false) => Assertion::TextEnd,
            (AnchorType::EndOfLine, true) => Assertion::LineEnd,
        }),
        Node::WordBoundary {
            invert,
            unicode_icase,
        } => Shape::Assertion(Assertion::Word {
            inverted: *invert,
            folded: *unicode_icase,
        }),
        Node::BackRef { .. } | Node::LookaroundAssertion { .. } => return None,
    })
}

fn ranges(set: &CodePointSet) -> Shape {
    let intervals = set.intervals().iter();
    Shape::Chars(intervals.map(|range| range.first..=range.last).collect())
}

/// A text of a class of the flag `v`, which folds as Unicode does.
fn string(text: &[u32], icase: bool) -> Shape {
    let chars = text.iter().map(|c| {
        let mut set = CodePointSet::new();
        set.add_one(*c);
        ranges(&if icase {
            add_icase_code_points(set, true)
        } else {
            set
        })
    });
    Shape::Cat(chars.collect())
}
