//! The part of the parser that reads instructions.

use crate::constant::{Constant, ConstantObject, Item};
use crate::inst::{BIG, BinaryOp, ConvertOp, FloatCond, IntCond, IntOp, OR_NULL, Op, Overflow, Region, UnaryOp, Value};
use crate::parser::{Parsed, Parser};
use crate::text::unhex;
use crate::types::Type;

impl Parser {
    /// The objects of a constant, the one it is first.
    pub(crate) fn constant(&mut self) -> Parsed<Constant> {
        self.punct('{')?;
        let objects = self.list('}', |p| {
            let ty = p.ty()?;
            p.punct('(')?;
            Ok(ConstantObject { ty, items: p.list(')', Self::item)? })
        })?;
        Ok(Constant { objects })
    }

    fn item(&mut self) -> Parsed<Item> {
        let word = self.word()?;
        Ok(match word.as_str() {
            "absent" => Item::Absent,
            "null" => Item::Null,
            "undefined" => Item::Undefined,
            "f32" => Item::F32(u32::try_from(self.float(&Type::F32)?).unwrap_or_default()),
            "f64" => Item::F64(self.float(&Type::F64)?),
            "str" => Item::Str(self.string()?),
            "bigint" => Item::BigInt(self.digits()?),
            "decimal" => Item::Decimal(self.decimal()?),
            "object" => Item::Object(self.number()?),
            "member" => Item::Member(self.number()?, Box::new(self.item()?)),
            _ => Item::Int(word.parse().or_else(|_| self.error(format!("`{word}` is not a part of a constant")))?),
        })
    }

    /// The hexadecimal digits of the 128 bits of a `decimal`.
    fn decimal(&mut self) -> Parsed<u128> {
        let word = self.word()?;
        u128::from_str_radix(&word, 16).or_else(|_| self.error(format!("`{word}` is not the bits of a decimal")))
    }

    /// An instruction, from its name to its operands.
    pub(crate) fn op(&mut self) -> Parsed<Op> {
        let word = self.word()?;
        let (head, suffix) = word.split_once('.').unwrap_or((&word, ""));
        if let Some(op) = self.typed(head, suffix)? {
            return Ok(op);
        }
        if let Some(op) = self.compared(head, suffix)? {
            return Ok(op);
        }
        if let Some(op) = self.stored(head, suffix)? {
            return Ok(op);
        }
        if let Some(op) = self.bytes_access(head, suffix)? {
            return Ok(op);
        }
        if let Some(region) = Region::from_suffix(suffix).filter(|_| head == "promise_new") {
            return Ok(Op::PromiseNew { region, ty: self.ty()? });
        }
        let op = if suffix.is_empty() { self.plain(head)? } else { None };
        op.map_or_else(|| self.error(format!("`{word}` is not an instruction")), Ok)
    }

    fn comma(&mut self) -> Parsed<()> {
        self.punct(',')
    }

    /// `, number`.
    fn tail_index(&mut self) -> Parsed<u32> {
        self.comma()?;
        self.number()
    }

    /// `, value`.
    fn next_value(&mut self) -> Parsed<Value> {
        self.comma()?;
        self.value()
    }

    fn pair(&mut self) -> Parsed<[Value; 2]> {
        Ok([self.value()?, self.next_value()?])
    }

    /// The instructions whose suffix is a type.
    fn typed(&mut self, head: &str, suffix: &str) -> Parsed<Option<Op>> {
        let convert = ConvertOp::from_name(head);
        if convert.is_none() && head != "iconst" && head != "fconst" {
            return Ok(None);
        }
        let ty = self.ty_named(suffix)?;
        Ok(Some(match convert {
            Some(op) => Op::Convert { op, ty, arg: self.value()? },
            None if head == "iconst" => Op::Iconst { ty, value: self.number()? },
            None => Op::Fconst { bits: self.float(&ty)?, ty },
        }))
    }

    /// The bits of a float constant.
    fn float(&mut self, ty: &Type) -> Parsed<u64> {
        let word = self.word()?;
        let bits = if let Some(hex) = word.strip_prefix("nan_") {
            u64::from_str_radix(hex, 16).ok()
        } else if *ty == Type::F32 {
            if word == "nan" { Some(f32::NAN) } else { word.parse().ok() }.map(|v| u64::from(v.to_bits()))
        } else {
            if word == "nan" { Some(f64::NAN) } else { word.parse().ok() }.map(f64::to_bits)
        };
        bits.map_or_else(|| self.error(format!("`{word}` is not a float")), Ok)
    }

    /// The arithmetic with its mode and the comparisons with their condition.
    fn compared(&mut self, head: &str, suffix: &str) -> Parsed<Option<Op>> {
        if let Some(op) = IntOp::from_name(head) {
            let (mode, unsigned) = suffix.strip_suffix(".unsigned").map_or((suffix, false), |mode| (mode, true));
            if mode == OR_NULL {
                let union = self.number()?;
                self.comma()?;
                return Ok(Some(Op::IntOrNull { union, op, unsigned, args: self.pair()? }));
            }
            let Some(overflow) = Overflow::from_name(mode) else { return Ok(None) };
            return Ok(Some(Op::Int { op, overflow, unsigned, args: self.pair()? }));
        }
        Ok(match (head, IntCond::from_name(suffix), FloatCond::from_name(suffix)) {
            ("icmp", Some(cond), _) => Some(Op::Icmp { cond, args: self.pair()? }),
            ("fcmp", _, Some(cond)) => Some(Op::Fcmp { cond, args: self.pair()? }),
            _ => None,
        })
    }

    /// The accesses to the bytes of a number, with the lowest first or the highest.
    fn bytes_access(&mut self, head: &str, suffix: &str) -> Parsed<Option<Op>> {
        Ok(match head {
            "load_bytes" => {
                let ty = suffix.split_once('.').filter(|(order, _)| *order == BIG).map(|(_, ty)| ty);
                let big = ty.is_some();
                let ty = self.ty_named(ty.unwrap_or(suffix))?;
                Some(Op::LoadBytes { ty, big, array: self.value()?, at: self.next_value()? })
            }
            "store_bytes" if suffix.is_empty() || suffix == BIG => {
                let (array, at, value) = (self.value()?, self.next_value()?, self.next_value()?);
                Some(Op::StoreBytes { big: suffix == BIG, array, at, value })
            }
            _ => None,
        })
    }

    /// The stores, with or without a barrier.
    fn stored(&mut self, head: &str, suffix: &str) -> Parsed<Option<Op>> {
        let barrier = suffix == "barrier";
        if !barrier && !suffix.is_empty() {
            return Ok(None);
        }
        Ok(Some(match head {
            "store_field" => {
                Op::StoreField { object: self.value()?, field: self.tail_index()?, value: self.next_value()?, barrier }
            }
            "store_elem" => {
                Op::StoreElem { array: self.value()?, index: self.next_value()?, value: self.next_value()?, barrier }
            }
            "array_push" => Op::ArrayPush { array: self.value()?, value: self.next_value()?, barrier },
            _ => return Ok(None),
        }))
    }

    /// The instructions without a suffix.
    fn plain(&mut self, head: &str) -> Parsed<Option<Op>> {
        if let Some(op) = BinaryOp::from_name(head) {
            return Ok(Some(Op::Binary { op, args: self.pair()? }));
        }
        if let Some(op) = UnaryOp::from_name(head) {
            return Ok(Some(Op::Unary { op, arg: self.value()? }));
        }
        if let Some(region) = Region::from_name(head) {
            return Ok(Some(Op::Alloc { region, ty: self.ty()?, capacity: self.tail_value()? }));
        }
        if let Some(op) = self.object(head)? {
            return Ok(Some(op));
        }
        if let Some(op) = self.call(head)? {
            return Ok(Some(op));
        }
        self.control(head)
    }

    fn object(&mut self, head: &str) -> Parsed<Option<Op>> {
        Ok(Some(match head {
            "strconst" => Op::Strconst(self.string()?),
            "bigconst" => Op::Bigconst(self.digits()?),
            "bytesconst" => Op::Bytesconst(self.bytes()?),
            "load_constant" => Op::LoadConstant(self.number()?),
            "null" => Op::Null,
            "undefined" => Op::Undefined,
            "frame_space" => {
                let mut types = vec![self.ty()?];
                while self.eat_punct(',') {
                    types.push(self.ty()?);
                }
                Op::FrameSpace(types)
            }
            "load_field" => Op::LoadField { object: self.value()?, field: self.tail_index()? },
            "has_field" => Op::HasField { object: self.value()?, field: self.tail_index()? },
            "load_elem" => Op::LoadElem { array: self.value()?, index: self.next_value()? },
            "array_truncate" => Op::ArrayTruncate { array: self.value()?, length: self.next_value()? },
            "load_global" => Op::LoadGlobal(self.number()?),
            "store_global" => Op::StoreGlobal { global: self.number()?, value: self.next_value()? },
            "make_union" => {
                Op::MakeUnion { union: self.number()?, member: self.tail_index()?, value: self.next_value()? }
            }
            "union_payload" => Op::UnionPayload { value: self.value()?, member: self.tail_index()? },
            "instance_of" | "checked_cast" => {
                let value = self.value()?;
                self.comma()?;
                let Type::Struct(shape) = self.ty()? else {
                    return self.error(format!("`{head}` takes a `struct` type"));
                };
                if head == "instance_of" { Op::InstanceOf { value, shape } } else { Op::CheckedCast { value, shape } }
            }
            "shape_index" => {
                let value = self.value()?;
                self.comma()?;
                self.punct('[')?;
                let shapes = self.list(']', |p| match p.ty()? {
                    Type::Struct(shape) => Ok(shape),
                    _ => p.error("`shape_index` takes `struct` types".to_owned()),
                })?;
                Op::ShapeIndex { value, shapes }
            }
            _ => return Ok(None),
        }))
    }

    /// The hexadecimal digits of some bytes, between quotes.
    fn bytes(&mut self) -> Parsed<Vec<u8>> {
        let digits = self.string()?;
        unhex(digits.as_bytes()).map_or_else(|| self.error("the digits of the bytes are wrong".to_owned()), Ok)
    }

    /// The decimal digits of a `bigint`.
    fn digits(&mut self) -> Parsed<String> {
        let word = self.word()?;
        let digits = word.strip_prefix('-').unwrap_or(&word);
        let valid = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
        if valid { Ok(word) } else { self.error(format!("`{word}` is not an integer")) }
    }

    fn call(&mut self, head: &str) -> Parsed<Option<Op>> {
        Ok(Some(match head {
            "make_closure" => Op::MakeClosure { function: self.symbol()?, env: self.tail_value()? },
            "bind_closure" => Op::BindClosure { closure: self.value()?, object: self.next_value()? },
            "call" => Op::Call { function: self.symbol()?, args: self.args()? },
            "call_indirect" => Op::CallIndirect { closure: self.value()?, args: self.args()? },
            "call_virtual" => Op::CallVirtual { object: self.value()?, slot: self.tail_index()?, args: self.args()? },
            "call_runtime" => Op::CallRuntime { function: self.name()?, args: self.args()? },
            "promise_wait" => {
                let (promise, state) = (self.value()?, self.next_value()?);
                self.comma()?;
                Op::PromiseWait { promise, state, resume: self.symbol()? }
            }
            "promise_own" => Op::PromiseOwn,
            "promise_of" => {
                let promise = self.value()?;
                let value = if self.eat_punct(',') { Some(self.name()?) } else { None };
                Op::PromiseOf { promise, value }
            }
            "array_of" => {
                let object = self.value()?;
                self.comma()?;
                Op::ArrayOf { object, element: self.name()? }
            }
            "promise_resolve" => Op::PromiseResolve { promise: self.value()?, value: self.tail_value()? },
            "promise_reject" => Op::PromiseReject { promise: self.value()?, error: self.next_value()? },
            _ => return Ok(None),
        }))
    }

    fn control(&mut self, head: &str) -> Parsed<Option<Op>> {
        Ok(Some(match head {
            "jump" => Op::Jump(self.edge()?),
            "branch" => {
                let cond = self.value()?;
                self.comma()?;
                let then = self.edge()?;
                self.comma()?;
                Op::Branch { cond, then, otherwise: self.edge()? }
            }
            "switch" => {
                let value = self.value()?;
                self.comma()?;
                let default = self.edge()?;
                self.punct('[')?;
                let cases = self.list(']', |p| {
                    let case = p.number()?;
                    p.punct(':')?;
                    Ok((case, p.edge()?))
                })?;
                Op::Switch { value, default, cases }
            }
            "return" => Op::Return(self.returned_value()),
            "throw" => Op::Throw(self.value()?),
            "begin" => Op::Begin { then: self.edge()? },
            "yield" => {
                let value = self.value()?;
                let tell = if self.eat_word("to") { Some(self.value()?) } else { None };
                self.comma()?;
                Op::Yield { value, tell, then: self.edge()? }
            }
            "suspend" => {
                let promise = self.value()?;
                self.comma()?;
                Op::Suspend { promise, then: self.edge()? }
            }
            "unreachable" => Op::Unreachable,
            "preempt_check" => Op::PreemptCheck,
            "safepoint" => Op::Safepoint,
            "breakpoint" => Op::Breakpoint,
            _ => return Ok(None),
        }))
    }
}
