//! The questions about the member that a union holds that the code before them has answered. A value of a union never
//! changes, so what a test told of it holds on every path from the test. The member that a union was made with tells
//! nothing: a list of a wider type says in its header what it is, and the question goes by the header.

use rtc_ir::inst::{BinaryOp, IntCond, UnaryOp};
use rtc_ir::{Edge, Function, Op, Value};
use rtc_types::fast_hash::{Map, Set};

use crate::asked::{self, Leaving};

/// Some members of a union, a bit each by their tags. The last bit is for all the tags from [`LAST`] on.
type Members = u64;

const LAST: u32 = Members::BITS - 1;

/// The members that each union may still hold, for those that a test said something of.
type Facts = asked::Facts<Value, Members>;

impl asked::Known for Members {
    fn join(&mut self, other: &Self) -> bool {
        let known = *self;
        *self |= other;
        *self != known
    }
}

/// A boolean that says whether a union holds one of some members.
type Question = (Value, Members);

/// What a function asks of its unions.
#[derive(Default)]
struct Questions {
    /// The union of each tag.
    tags: Map<Value, Value>,
    asked: Map<Value, Question>,
    /// The unions that a question or a test may learn something of.
    read: Set<Value>,
}

/// The value of each question of `function` that the tests before it answer.
pub(crate) fn answers(function: &Function, order: &[usize]) -> Map<Value, bool> {
    let questions = Questions::of(function, order);
    let mut answers = Map::default();
    if questions.asked.is_empty() {
        return answers;
    }
    for (block, facts) in asked::states(&questions, function, order).into_iter().enumerate() {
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
        let mut constants = Map::default();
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
        let unions = questions.tags.values().chain(questions.asked.values().map(|(union, _)| union)).copied();
        (questions.read, _) = asked::leading(function, unions, |value| value);
        questions
    }

    /// The edges of `op`, each with what taking it says of a union.
    fn told<'o>(&self, op: &'o Op) -> Vec<(&'o Edge, Option<Question>)> {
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

impl asked::Questions for Questions {
    type Name = Value;
    type Known = Members;

    fn asked(&self) -> &Set<Value> {
        &self.read
    }

    fn name(&self, value: Value) -> Value {
        value
    }

    fn leaving<'o>(&self, op: &'o Op, facts: &Facts) -> Vec<Leaving<'o, Value, Members>> {
        let left = |(union, members): Question| (union, facts.get(&union).copied().unwrap_or(Members::MAX) & members);
        let taken = self.told(op).into_iter().filter_map(|(edge, told)| {
            let told = told.map(left);
            told.is_none_or(|(_, members)| members != 0).then_some(Leaving { edge, is_plain: true, told })
        });
        taken.collect()
    }
}
