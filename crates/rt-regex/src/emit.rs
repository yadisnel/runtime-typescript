//! Regex compiler back-end: transforms IR into a CompiledRegex

use crate::bytesearch::TruncatedAsciiBitmap;
use crate::insn::{
    CompiledRegex, InlineLoopBounds, Insn, LoopBounds, MAX_CHAR_SET_LENGTH, pack_char_set,
};
use crate::ir;
use crate::ir::Node;
use crate::parse::Error;
use crate::startpredicate;
use crate::types::{BracketContents, CaptureGroupID, LoopID};
use crate::unicode;
use core::convert::TryInto;
use core::ops::Range;

/// \return the bounds of a loop with the given quantifier.
fn loop_bounds(quant: &ir::Quantifier) -> LoopBounds {
    // If the loop is unbounded, just use usize::MAX, as we cannot match more
    // characters than that.
    LoopBounds {
        min: quant.min,
        max: quant.max.unwrap_or(usize::MAX),
    }
}

/// \return an anchor instruction for a given IR anchor.
fn make_anchor(anchor_type: ir::AnchorType, multiline: bool) -> Insn {
    match anchor_type {
        ir::AnchorType::StartOfLine => Insn::StartOfLine { multiline },
        ir::AnchorType::EndOfLine => Insn::EndOfLine { multiline },
    }
}

/// Return an inline bitmap if every member of the bracket fits.
fn bracket_as_ascii(bc: &BracketContents) -> Option<TruncatedAsciiBitmap> {
    let mut result = TruncatedAsciiBitmap::default();
    // We just assume that inverted brackets contain non-ASCII characters.
    if bc.invert {
        return None;
    }
    for r in bc.cps.intervals() {
        debug_assert!(r.first <= r.last);
        let valid = TruncatedAsciiBitmap::VALID_RANGE;
        if r.first < u32::from(*valid.start()) || r.last > u32::from(*valid.end()) {
            return None;
        }
        for bit in r.first..=r.last {
            result.set(bit as u8)
        }
    }
    Some(result)
}

/// Return an instruction holding the bracket's ranges inline, if they fit.
fn bracket_as_ranges(bc: &BracketContents) -> Option<Insn> {
    // Inline ranges have no invert flag.
    if bc.invert {
        return None;
    }
    let ivs = bc.cps.intervals();
    if ivs.iter().all(|iv| iv.last <= 0x7F) {
        // All ASCII, so every bound fits in a byte.
        let ascii = |i: usize| [ivs[i].first as u8, (ivs[i].last - ivs[i].first) as u8];
        return match ivs.len() {
            1 => Some(Insn::AsciiRanges1(core::array::from_fn(ascii))),
            2 => Some(Insn::AsciiRanges2(core::array::from_fn(ascii))),
            3 => Some(Insn::AsciiRanges3(core::array::from_fn(ascii))),
            _ => None,
        };
    }
    match ivs {
        [iv] => Some(Insn::CodePointRange([iv.first, iv.last - iv.first])),
        _ => None,
    }
}

/// Type which wraps up the context needed to emit a CompiledRegex.
struct Emitter {
    result: CompiledRegex,

    // Number of loops seen so far.
    next_loop_id: LoopID,

    // List of group names, in order, with empties for unnamed groups.
    group_names: Vec<Box<str>>,
}

impl Emitter {
    // Emit a sequence of code points, in a UTF-16 friendly way.
    fn emit_code_point_sequence(&mut self, cps: &[u32], icase: bool) -> Result<(), Error> {
        let unicode = self.result.flags.unicode_or_unicode_sets();
        for &cp in cps {
            let chars = unicode::expand_code_point(cp, icase, unicode);
            let node = match chars.len() {
                0 => panic!("Char should always unfold to at least itself"),
                1 => Node::Char { c: chars[0] },
                2..=MAX_CHAR_SET_LENGTH => Node::CharSet(chars),
                _ => panic!("Unicode case fold exceeded maximum expansion"),
            };
            self.emit_node(&node)?;
        }
        Ok(())
    }

    /// Lower a `Node::StringSet` to a tree of the strings by their characters.
    /// At one position only the strings of one path of the tree match, each a
    /// prefix of the next, so trying the longer ones first keeps the order of
    /// the set and a character that no string has costs one step.
    fn emit_string_set(&mut self, alternatives: &[Box<[u32]>], icase: bool) -> Result<(), Error> {
        let mut strings: Vec<&[u32]> = alternatives.iter().map(|text| &**text).collect();
        strings.sort_unstable();
        strings.dedup();
        if strings.is_empty() {
            // Empty string sets always fail.
            self.emit_insn(Insn::JustFail);
            return Ok(());
        }
        self.emit_strings(&strings, 0, icase)
    }

    /// Emit what is left of \p strings, which are sorted, are different and
    /// have the same first \p depth characters.
    fn emit_strings(
        &mut self,
        strings: &[&[u32]],
        mut depth: usize,
        icase: bool,
    ) -> Result<(), Error> {
        let mut strings = strings;
        // The alternatives to fix up with the end of these strings.
        let mut ends: Vec<u32> = Vec::new();
        loop {
            if strings[0].len() == depth {
                strings = &strings[1..];
                if strings.is_empty() {
                    break;
                }
                // The longer strings, or the one that ends here.
                ends.push(self.emit_insn_offset(Insn::Alt { secondary: 0 }));
            }
            let next = strings[0][depth];
            if strings.iter().any(|text| text[depth] != next) {
                self.emit_branch(strings, depth, icase)?;
                break;
            }
            self.emit_code_point_sequence(&[next], icase)?;
            depth += 1;
        }
        // When the longer strings fail, the position is again the one where the
        // shorter one ended, which has nothing left to match.
        let end = self.next_offset();
        for alt in ends {
            match self.get_insn(alt) {
                Insn::Alt { secondary } => *secondary = end,
                _ => unreachable!("Instruction should be Alt"),
            }
        }
        Ok(())
    }

    /// Emit a `Branch` to each group of \p strings with the same character at
    /// \p depth, where they have more than one.
    fn emit_branch(&mut self, strings: &[&[u32]], depth: usize, icase: bool) -> Result<(), Error> {
        let unicode = self.result.flags.unicode_or_unicode_sets();
        let table = self.result.branches.len();
        let index = u32::try_from(table).map_err(|_| Error {
            text: "Too many branches".to_string(),
        })?;
        self.result.branches.push(Box::default());
        self.emit_insn(Insn::Branch(index));
        let mut ways: Vec<(u32, u32)> = Vec::new();
        let mut jumps: Vec<u32> = Vec::new();
        for group in strings.chunk_by(|a, b| a[depth] == b[depth]) {
            let start = self.next_offset();
            let chars = unicode::expand_code_point(group[0][depth], icase, unicode);
            ways.extend(chars.into_iter().map(|c| (c, start)));
            self.emit_strings(group, depth, icase)?;
            jumps.push(self.emit_insn_offset(Insn::Jump { target: 0 }));
        }
        ways.sort_unstable();
        self.result.branches[table] = ways.into_boxed_slice();
        let end = self.next_offset();
        for jump in jumps {
            match self.get_insn(jump) {
                Insn::Jump { target } => *target = end,
                _ => unreachable!("Instruction should be Jump"),
            }
        }
        Ok(())
    }

    /// Emit an instruction.
    /// Return the "instruction" as an index.
    fn emit_insn(&mut self, insn: Insn) {
        self.result.insns.push(insn);
    }

    /// Get an instruction at a given index.
    fn get_insn(&mut self, idx: u32) -> &mut Insn {
        &mut self.result.insns[idx as usize]
    }

    /// \return the offset of the next instruction emitted.
    fn next_offset(&self) -> u32 {
        self.result.insns.len() as u32
    }

    fn emit_insn_offset(&mut self, insn: Insn) -> u32 {
        let ret = self.next_offset();
        self.emit_insn(insn);
        ret
    }

    /// Emit the `EnterLoop` or `EnterLoopLarge` instruction for a loop,
    /// followed by resets for the capture groups it contains.
    /// \return the offset of the loop instruction.
    fn emit_enter_loop(&mut self, quant: &ir::Quantifier, enclosed_groups: Range<u16>) -> u32 {
        let loop_id = self.next_loop_id;
        self.next_loop_id += 1;
        self.result.loops += 1;
        let greedy = quant.greedy;
        let bounds = loop_bounds(quant);
        let insn = match InlineLoopBounds::try_from(bounds) {
            Ok(bounds) => Insn::EnterLoop {
                loop_id,
                greedy,
                bounds,
                exit: 0,
            },
            Err(()) => {
                let large = &mut self.result.large_loop_bounds;
                let id = large.len().try_into().expect("Too many loop bounds");
                large.push(bounds);
                Insn::EnterLoopLarge {
                    loop_id,
                    greedy,
                    bounds: id,
                    exit: 0,
                }
            }
        };
        let loop_insn = self.emit_insn_offset(insn);
        for gid in enclosed_groups {
            self.emit_insn(Insn::ResetCaptureGroup(gid))
        }
        loop_insn
    }

    /// Emit instructions corresponding to a given node.
    fn emit_node(&mut self, node: &Node) -> Result<(), Error> {
        enum Emitter<'a> {
            Node(&'a Node),
            NodeLoopFinish {
                loop_instruction_index: u32,
            },
            NodeLookaroundAssertionFinish {
                lookaround_instruction_index: u32,
            },
            NodeAltMiddle {
                alt_instruction_index: u32,
                right_node: &'a Node,
            },
            NodeAltFinish {
                alt_instruction_index: u32,
                jump_instruction_index: u32,
                right_branch_index: u32,
            },
            EndCaptureGroup {
                group: CaptureGroupID,
            },
        }

        let mut stack = vec![Emitter::Node(node)];

        while let Some(inst) = stack.pop() {
            match inst {
                Emitter::NodeLoopFinish {
                    loop_instruction_index,
                } => {
                    self.emit_insn(Insn::LoopAgain {
                        begin: loop_instruction_index,
                    });
                    // Fix up our loop exit.
                    let exit = self.next_offset();
                    match self.get_insn(loop_instruction_index) {
                        Insn::EnterLoop { exit: e, .. } | Insn::EnterLoopLarge { exit: e, .. } => {
                            *e = exit
                        }
                        _ => panic!("Should be an EnterLoop instruction"),
                    }
                }
                Emitter::NodeLookaroundAssertionFinish {
                    lookaround_instruction_index,
                } => {
                    self.emit_insn(Insn::Goal);
                    // Fix up the continuation.
                    let next_insn = self.next_offset();
                    match self.get_insn(lookaround_instruction_index) {
                        Insn::Lookbehind { continuation, .. } => *continuation = next_insn,
                        Insn::Lookahead { continuation, .. } => *continuation = next_insn,
                        _ => panic!("Should be a Lookaround instruction"),
                    }
                }
                Emitter::NodeAltMiddle {
                    alt_instruction_index,
                    right_node,
                } => {
                    let jump_insn = self.emit_insn_offset(Insn::Jump { target: 0 });
                    let right_branch = self.next_offset();
                    stack.push(Emitter::NodeAltFinish {
                        alt_instruction_index,
                        jump_instruction_index: jump_insn,
                        right_branch_index: right_branch,
                    });
                    stack.push(Emitter::Node(right_node));
                }
                Emitter::NodeAltFinish {
                    alt_instruction_index,
                    jump_instruction_index,
                    right_branch_index,
                } => {
                    let exit = self.next_offset();
                    // Fix up our jump targets.
                    match self.get_insn(alt_instruction_index) {
                        Insn::Alt { secondary } => *secondary = right_branch_index,
                        _ => panic!("Should be an Alt instruction"),
                    }
                    match self.get_insn(jump_instruction_index) {
                        Insn::Jump { target } => *target = exit,
                        _ => panic!("Should be a Jump instruction"),
                    }
                }
                Emitter::EndCaptureGroup { group } => self.emit_insn(Insn::EndCaptureGroup(group)),
                Emitter::Node(node) => match node {
                    Node::Empty => {}
                    Node::Goal => self.emit_insn(Insn::Goal),
                    Node::Char { c } => self.emit_insn(Insn::CodePointRange([*c, 0])),
                    Node::Cat(children) => {
                        for nn in children.iter().rev() {
                            stack.push(Emitter::Node(nn));
                        }
                    }
                    Node::Alt(left, right) => {
                        // Alternation is followed by the primary branch and has a jump to secondary
                        // branch. After primary branch, jump to the continuation.
                        let alt_insn = self.emit_insn_offset(Insn::Alt { secondary: 0 });
                        stack.push(Emitter::NodeAltMiddle {
                            alt_instruction_index: alt_insn,
                            right_node: right,
                        });
                        stack.push(Emitter::Node(left));
                    }
                    Node::Bracket(contents) => {
                        if let Some(insn) = bracket_as_ranges(contents) {
                            self.emit_insn(insn)
                        } else if let Some(ascii_contents) = bracket_as_ascii(contents) {
                            self.emit_insn(Insn::AsciiBracket(ascii_contents))
                        } else {
                            let idx = self.result.brackets.len();
                            self.result.brackets.push(contents.clone());
                            let Ok(idx) = idx.try_into() else {
                                return Err(Error {
                                    text: "Too many brackets".to_string(),
                                });
                            };
                            self.emit_insn(Insn::Bracket(idx))
                        }
                    }
                    Node::StringSet {
                        alternatives,
                        icase,
                    } => self.emit_string_set(alternatives, *icase)?,
                    Node::MatchAny => self.emit_insn(Insn::MatchAny),
                    Node::MatchAnyExceptLineTerminator => {
                        self.emit_insn(Insn::MatchAnyExceptLineTerminator)
                    }
                    Node::Anchor {
                        anchor_type,
                        multiline,
                    } => self.emit_insn(make_anchor(*anchor_type, *multiline)),
                    Node::Loop {
                        loopee,
                        quant,
                        enclosed_groups,
                    } => {
                        let loop_insn = self.emit_enter_loop(quant, enclosed_groups.clone());
                        stack.push(Emitter::NodeLoopFinish {
                            loop_instruction_index: loop_insn,
                        });
                        stack.push(Emitter::Node(loopee));
                    }
                    Node::Loop1CharBody { loopee, quant } => {
                        match InlineLoopBounds::try_from(loop_bounds(quant)) {
                            Ok(bounds) => {
                                let id = self.result.loop1char_ips.len();
                                self.result.loop1char_ips.push(self.next_offset());
                                self.emit_insn(Insn::Loop1CharBody {
                                    id: id.try_into().expect("Too many 1-char loops"),
                                    bounds,
                                    greedy: quant.greedy,
                                });
                            }
                            Err(()) => {
                                // Too large for a 1-char loop: emit an ordinary
                                // loop. It contains no capture groups.
                                let loop_insn = self.emit_enter_loop(quant, 0..0);
                                stack.push(Emitter::NodeLoopFinish {
                                    loop_instruction_index: loop_insn,
                                });
                            }
                        }
                        stack.push(Emitter::Node(loopee));
                    }
                    Node::CaptureGroup { id, contents, name } => {
                        let group = *id;
                        self.result.groups += 1;
                        self.group_names.push(name.as_deref().unwrap_or("").into());
                        self.emit_insn(Insn::BeginCaptureGroup(group));
                        stack.push(Emitter::EndCaptureGroup { group });
                        stack.push(Emitter::Node(contents));
                    }
                    Node::LookaroundAssertion {
                        negate,
                        backwards,
                        start_group,
                        end_group,
                        contents,
                    } => {
                        let lookaround = if *backwards {
                            self.emit_insn_offset(Insn::Lookbehind {
                                negate: *negate,
                                start_group: *start_group,
                                end_group: *end_group,
                                continuation: 0,
                            })
                        } else {
                            self.emit_insn_offset(Insn::Lookahead {
                                negate: *negate,
                                start_group: *start_group,
                                end_group: *end_group,
                                continuation: 0,
                            })
                        };
                        stack.push(Emitter::NodeLookaroundAssertionFinish {
                            lookaround_instruction_index: lookaround,
                        });
                        stack.push(Emitter::Node(contents));
                    }
                    &Node::WordBoundary {
                        invert,
                        unicode_icase,
                    } => {
                        if unicode_icase {
                            self.emit_insn(Insn::WordBoundaryUnicodeICase { invert })
                        } else {
                            self.emit_insn(Insn::WordBoundary { invert })
                        }
                    }
                    &Node::BackRef { group, icase } => {
                        debug_assert!(group >= 1, "Group should not be zero");
                        // -1 because \1 matches the first capture group, which has index 0.
                        self.emit_insn(Insn::BackRef {
                            group: group - 1,
                            icase,
                        })
                    }

                    Node::CharSet(chars) => {
                        debug_assert!(chars.len() <= MAX_CHAR_SET_LENGTH);
                        if chars.is_empty() {
                            self.emit_insn(Insn::JustFail);
                        } else {
                            let mut arr = [chars[0]; MAX_CHAR_SET_LENGTH];
                            arr[..chars.len()].copy_from_slice(chars.as_slice());
                            self.emit_insn(pack_char_set(arr))
                        }
                    }
                },
            }
        }
        Ok(())
    }
}

/// Compile the given IR to a CompiledRegex, or fail if it is too large.
pub fn emit(n: &ir::Regex) -> Result<CompiledRegex, Error> {
    let unit_start_pred = startpredicate::unit_predicate_for_re(n);
    let mut emitter = Emitter {
        next_loop_id: 0,
        group_names: Vec::new(),
        result: CompiledRegex {
            insns: Vec::new(),
            brackets: Vec::new(),
            branches: Vec::new(),
            loop1char_ips: Vec::new(),
            large_loop_bounds: Vec::new(),
            loops: 0,
            groups: 0,
            group_names: Box::new([]),
            flags: n.flags,
            start_pred: startpredicate::predicate_for_re(n, &unit_start_pred),
            unit_start_pred,
        },
    };
    emitter.emit_node(&n.node)?;
    // Jump targets are u32.
    if emitter.result.insns.len() > u32::MAX as usize {
        return Err(Error {
            text: "Too many instructions".to_string(),
        });
    }
    let mut result = emitter.result;
    // Populate group names, unless all are empty.
    debug_assert!(
        result.group_names.is_empty(),
        "Group names should not be set"
    );
    if emitter.group_names.iter().any(|s| !s.is_empty()) {
        result.group_names = emitter.group_names.into_boxed_slice();
    }
    debug_assert!(
        result.group_names.is_empty() || result.group_names.len() == result.groups as usize
    );
    Ok(result)
}
