//! The questions about the member that a union holds that the code before them has answered. A value of a union never
//! changes, so what a test told of it holds on every path from the test. The member that a union was made with tells
//! nothing: a list of a wider type says in its header what it is, and the question goes by the header.

use std::collections::HashMap;

use rtc_ir::cfg::Cfg;
use rtc_ir::inst::{BinaryOp, IntCond, UnaryOp};
use rtc_ir::{Edge, Function, Op, Value};

/// Some members of a union, a bit each by their tags. The last bit is for all the tags from [`LAST`] on.
type Members = u64;

const LAST: u32 = Members::BITS - 1;

/// The members that each union may still hold, for those that a test said something of.
type Facts = HashMap<Value, Members>;

/// A boolean that says whether a union holds one of some members.
type Question = (Value, Members);

/// What a function asks of its unions.
#[derive(Default)]
struct Questions {
    /// The union of each tag.
    tags: HashMap<Value, Value>,
    asked: HashMap<Value, Question>,
}

/// The value of each question of `function` that the tests before it answer.
pub(crate) fn answers(function: &Function) -> HashMap<Value, bool> {
    let order = Cfg::new(function).blocks_in_order();
    let questions = Questions::of(function, &order);
    let mut answers = HashMap::new();
    if questions.asked.is_empty() {
        return answers;
    }
    for (block, facts) in questions.states(function, &order).into_iter().enumerate() {
        let Some(facts) = facts else { continue };
        for result in function.blocks[block].insts.iter().filter_map(|inst| inst.result) {
            let Some((union, members)) = questions.asked.get(&result) else { continue };
            let Some(known) = facts.get(union) else { continue };
            if known & !members == 0 {
                answers.insert(result, true);
            } else if known & members == 0 {
                answers.insert(result, false);
            }
        }
    }
    answers
}

/// The bit of the member with the tag `tag`; none for one that has no bit of its own.
fn bit(tag: i64) -> Option<Members> {
    u32::try_from(tag).ok().filter(|tag| *tag < LAST).map(|tag| 1 << tag)
}

impl Questions {
    fn of(function: &Function, order: &[usize]) -> Self {
        let mut questions = Self::default();
        let mut constants = HashMap::new();
        for inst in order.iter().flat_map(|block| &function.blocks[*block].insts) {
            let Some(result) = inst.result else { continue };
            let asked = match &inst.op {
                Op::Iconst { value, .. } => {
                    constants.insert(result, *value);
                    None
                }
                Op::Unary { op: UnaryOp::UnionTag, arg } => {
                    questions.tags.insert(result, *arg);
                    None
                }
                Op::Icmp { cond, args: [tag, member] } => {
                    let union = questions.tags.get(tag).copied();
                    let member = constants.get(member).and_then(|member| bit(*member));
                    union.zip(member).and_then(|(union, member)| match cond {
                        IntCond::Eq => Some((union, member)),
                        IntCond::Ne => Some((union, !member)),
                        _ => None,
                    })
                }
                Op::Unary { op: UnaryOp::Bnot, arg } => questions.asked.get(arg).map(|(union, some)| (*union, !some)),
                Op::Binary { op: BinaryOp::Bor, args: [one, other] } => {
                    let both = questions.asked.get(one).zip(questions.asked.get(other));
                    both.filter(|(one, other)| one.0 == other.0).map(|(one, other)| (one.0, one.1 | other.1))
                }
                _ => None,
            };
            questions.asked.extend(asked.map(|asked| (result, asked)));
        }
        questions
    }

    /// What is known at the start of each block; none for one that nothing reaches.
    fn states(&self, function: &Function, order: &[usize]) -> Vec<Option<Facts>> {
        let mut states: Vec<Option<Facts>> = vec![None; function.blocks.len()];
        states[0] = Some(Facts::new());
        let mut changed = true;
        while changed {
            changed = false;
            for &block in order {
                let Some(facts) = states[block].clone() else { continue };
                for inst in &function.blocks[block].insts {
                    if let Some(unwind) = &inst.unwind {
                        changed |= join(&mut states[unwind.block.0 as usize], given(function, unwind, &facts, false));
                    }
                    for (edge, told) in self.leaving(&inst.op) {
                        let mut facts = facts.clone();
                        if let Some((union, members)) = told {
                            let left = facts.get(&union).copied().unwrap_or(Members::MAX) & members;
                            if left == 0 {
                                continue;
                            }
                            facts.insert(union, left);
                        }
                        changed |= join(&mut states[edge.block.0 as usize], given(function, edge, &facts, true));
                    }
                }
            }
        }
        states
    }

    /// The edges of `op`, each with what taking it says of a union.
    fn leaving<'o>(&self, op: &'o Op) -> Vec<(&'o Edge, Option<Question>)> {
        match op {
            Op::Branch { cond, then, otherwise } => {
                let asked = self.asked.get(cond).copied();
                vec![(then, asked), (otherwise, asked.map(|(union, members)| (union, !members)))]
            }
            Op::Switch { value, default, cases } => {
                let union = self.tags.get(value).copied();
                let mut others = Members::MAX;
                let mut edges = Vec::with_capacity(cases.len() + 1);
                for (tag, edge) in cases {
                    others &= !bit(*tag).unwrap_or(0);
                    edges.push((edge, union.zip(bit(*tag))));
                }
                edges.push((default, union.map(|union| (union, others))));
                edges
            }
            op => op.edges().into_iter().map(|edge| (edge, None)).collect(),
        }
    }
}

/// What holds of `facts` in the block of `edge`, whose parameters take what is known of the arguments of a plain edge.
fn given(function: &Function, edge: &Edge, facts: &Facts, is_plain: bool) -> Facts {
    let params = &function.blocks[edge.block.0 as usize].params;
    let mut left = facts.clone();
    left.retain(|union, _| params.iter().all(|param| param.value != *union));
    if is_plain {
        let known = params.iter().zip(&edge.args).filter_map(|(param, arg)| Some((param.value, *facts.get(arg)?)));
        left.extend(known);
    }
    left
}

/// Leaves in `state` what holds in it and in `facts`; whether it changed.
fn join(state: &mut Option<Facts>, facts: Facts) -> bool {
    let Some(state) = state else {
        *state = Some(facts);
        return true;
    };
    let mut changed = false;
    state.retain(|union, known| {
        let Some(other) = facts.get(union) else {
            changed = true;
            return false;
        };
        changed |= *known | other != *known;
        *known |= other;
        true
    });
    changed
}
