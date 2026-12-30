//! The expressions of a generated program, each one made for the type it must have.

use super::{Kind, MAX_DEPTH, Writer};

/// Numbers at the edges of what the operators do.
const NUMBERS: [&str; 16] = [
    "0",
    "1",
    "-1",
    "2",
    "3",
    "7",
    "10",
    "0.5",
    "-0.25",
    "1e21",
    "1e-7",
    "255",
    "2147483647",
    "-2147483648",
    "4294967296",
    "9007199254740991",
];
/// Texts with characters of one, two, three and four bytes.
const TEXTS: [&str; 10] =
    ["\"\"", "\"a\"", "\"b c\"", "\"é\"", "\"€uro\"", "\"😀\"", "\"12\"", "\" x \"", "\"A-b-C\"", "\"line\\nbreak\""];

impl Writer {
    /// An expression of type `kind`, `depth` levels under the statement.
    pub(super) fn expression(&mut self, kind: Kind, depth: u32) -> String {
        if depth >= MAX_DEPTH || self.random.one_in(3) {
            return self.leaf(kind, depth);
        }
        if self.random.one_in(5)
            && let Some(call) = self.call(kind, depth)
        {
            return call;
        }
        if self.random.one_in(8) {
            let (test, yes, no) =
                (self.test(depth + 1), self.expression(kind, depth + 1), self.expression(kind, depth + 1));
            return format!("({test} ? {yes} : {no})");
        }
        let next = depth + 1;
        if let Some(limit) = kind.limit() {
            return self.integer(kind, limit, next);
        }
        match kind {
            Kind::Number => self.number(next),
            Kind::Text => self.text(next),
            Kind::Boolean => self.test(next),
            Kind::Numbers => self.numbers(next),
            Kind::Texts => self.texts(next),
            Kind::Point => self.point(next),
            _ => self.leaf(kind, depth),
        }
    }

    /// A variable of type `kind`, or the simplest value of it.
    fn leaf(&mut self, kind: Kind, depth: u32) -> String {
        let names: Vec<String> = self.scope.iter().filter(|one| one.kind == kind).map(|one| one.name.clone()).collect();
        if !names.is_empty() && !self.random.one_in(4) {
            return names[self.random.below(u32::try_from(names.len()).unwrap_or(1)) as usize].clone();
        }
        if let Some((limit, is_signed)) = kind.limit() {
            let value = i64::from(self.random.below(limit));
            return if is_signed && self.random.one_in(2) { format!("{}", -value) } else { format!("{value}") };
        }
        // Past the last level nothing has parts.
        let next = depth.max(MAX_DEPTH - 1) + 1;
        match kind {
            Kind::Number | Kind::Byte | Kind::Integer | Kind::Word | Kind::Long | Kind::Size => {
                (*self.random.one(&NUMBERS.each_ref())).to_owned()
            }
            Kind::Text => (*self.random.one(&TEXTS.each_ref())).to_owned(),
            Kind::Boolean => format!("b({})", self.random.one_in(2)),
            Kind::Numbers => format!("[{}, {}]", self.leaf_number(), self.leaf_number()),
            Kind::Texts => format!("[{}, {}]", self.leaf(Kind::Text, next), self.leaf(Kind::Text, next)),
            Kind::Pair => format!("[{}, {}]", self.leaf_number(), self.leaf(Kind::Text, next)),
            Kind::Point => format!("{{ x: {}, name: {} }}", self.leaf_number(), self.leaf(Kind::Text, next)),
            Kind::Shape => {
                let class = self.random.one(&["Shape", "Square", "Circle"]);
                format!("new {class}({})", self.leaf_number())
            }
            Kind::Either => {
                let test = self.leaf(Kind::Boolean, next);
                format!("either({test}, {}, {})", self.leaf_number(), self.leaf(Kind::Text, next))
            }
            Kind::Table => {
                let (first, second) = (self.leaf(Kind::Text, next), self.leaf(Kind::Text, next));
                format!(
                    "new Map<string, number>([[{first}, {}], [{second}, {}]])",
                    self.leaf_number(),
                    self.leaf_number()
                )
            }
            Kind::Marks => format!("new Set<number>([{}, {}])", self.leaf_number(), self.leaf_number()),
            Kind::Function => {
                let operator = self.random.one(&["+", "-", "*"]);
                format!("((value: number) => value {operator} {})", self.parenthesized())
            }
        }
    }

    fn leaf_number(&mut self) -> String {
        self.leaf(Kind::Number, MAX_DEPTH)
    }

    /// A number without a sign before it, for the right side of an operator.
    fn parenthesized(&mut self) -> String {
        let number = self.leaf_number();
        if number.starts_with('-') { format!("({number})") } else { number }
    }

    /// The call of a function that gives a `kind`.
    fn call(&mut self, kind: Kind, depth: u32) -> Option<String> {
        let waits = self.waits;
        let found: Vec<_> =
            self.functions.iter().filter(|one| one.result == kind && (waits || !one.is_async)).cloned().collect();
        let count = u32::try_from(found.len()).ok().filter(|count| *count > 0)?;
        let function = &found[self.random.below(count) as usize];
        let arguments: Vec<String> =
            function.parameters.iter().map(|parameter| self.expression(*parameter, depth + 2)).collect();
        let call = format!("{}({})", function.name, arguments.join(", "));
        Some(if function.is_async { format!("(await {call})") } else { call })
    }

    fn number(&mut self, depth: u32) -> String {
        let one = self.expression(Kind::Number, depth);
        match self.random.below(12) {
            0..=3 => {
                let operator = self.random.one(&["+", "-", "*", "/", "%"]);
                let other = self.expression(Kind::Number, depth);
                format!("(n({one}) {operator} n({other}))")
            }
            4 => {
                let operator = self.random.one(&["&", "|", "^", "<<", ">>", ">>>"]);
                let other = self.expression(Kind::Number, depth);
                // The official compiler takes `<< n(` for the start of a list of types.
                format!("(n({one}) {operator} (n({other})))")
            }
            5 => {
                let name = self.random.one(&["abs", "floor", "ceil", "round", "trunc", "sign", "sqrt"]);
                format!("Math.{name}({one})")
            }
            6 => {
                let other = self.expression(Kind::Number, depth);
                let name = self.random.one(&["min", "max"]);
                format!("Math.{name}({one}, {other})")
            }
            7 => format!("{}.length", self.expression(Kind::Text, depth)),
            8 => {
                let list = self.expression(Kind::Numbers, depth);
                format!("{list}.reduce((sum, value) => sum + value, {one})")
            }
            9 => {
                let (shape, method) = (self.leaf(Kind::Shape, depth), self.random.one(&["area", "grow"]));
                format!("{shape}.{method}({one})")
            }
            10 => {
                let point = self.expression(Kind::Point, depth);
                let test = self.test(depth);
                format!("(maybe({test}, {point})?.inner?.x ?? {one})")
            }
            _ => {
                let function = self.leaf(Kind::Function, depth);
                format!("{function}({one})")
            }
        }
    }

    /// An integer that its operations cannot take out of its range. A type without sign has no subtraction.
    fn integer(&mut self, kind: Kind, (limit, is_signed): (u32, bool), depth: u32) -> String {
        let (one, other) = (self.leaf(kind, depth), self.leaf(kind, depth));
        let operators: &[&str] = if is_signed { &["+", "*", "-"] } else { &["+", "*"] };
        let operator = self.random.one(operators);
        format!("((({one}) {operator} ({other})) % {limit})")
    }

    fn text(&mut self, depth: u32) -> String {
        let one = self.expression(Kind::Text, depth);
        match self.random.below(10) {
            0 | 1 => format!("({one} + {})", self.expression(Kind::Text, depth)),
            2 | 3 => {
                let kind = self.kind();
                let value = self.expression(kind, depth);
                format!("`<${{{}}}>`", Self::text_of(&value, kind))
            }
            4 => {
                let method = self.random.one(&["toUpperCase", "toLowerCase", "trim"]);
                format!("{one}.{method}()")
            }
            5 => {
                let (from, to) = (self.random.below(4), self.random.below(8));
                let method = self.random.one(&["slice", "substring"]);
                format!("{one}.{method}({from}, {to})")
            }
            6 => format!("{one}.repeat({})", self.random.below(3)),
            7 => format!("{}.join({})", self.expression(Kind::Texts, depth), self.leaf(Kind::Text, depth)),
            8 => format!("{one}.split(\"\").reverse().join(\"\")"),
            _ => format!("{}.label", self.leaf(Kind::Shape, depth)),
        }
    }

    /// A condition.
    pub(super) fn test(&mut self, depth: u32) -> String {
        if depth >= MAX_DEPTH {
            return self.leaf(Kind::Boolean, depth);
        }
        let next = depth + 1;
        match self.random.below(8) {
            0..=2 => {
                let operator = self.random.one(&["<", "<=", ">", ">=", "===", "!=="]);
                let (one, other) = (self.expression(Kind::Number, next), self.expression(Kind::Number, next));
                format!("(n({one}) {operator} n({other}))")
            }
            3 => {
                let operator = self.random.one(&["<", ">=", "===", "!=="]);
                let (one, other) = (self.expression(Kind::Text, next), self.expression(Kind::Text, next));
                format!("(s({one}) {operator} s({other}))")
            }
            4 => {
                let operator = self.random.one(&["&&", "||"]);
                format!("({} {operator} {})", self.test(next), self.test(next))
            }
            5 => format!("!{}", self.test(next)),
            6 => format!("{}.has({})", self.leaf(Kind::Table, next), self.expression(Kind::Text, next)),
            _ => format!("isSquare({})", self.leaf(Kind::Shape, next)),
        }
    }

    fn numbers(&mut self, depth: u32) -> String {
        let list = self.expression(Kind::Numbers, depth);
        match self.random.below(7) {
            0 => format!("[...{list}, {}]", self.expression(Kind::Number, depth)),
            1 => format!("{list}.map({})", self.leaf(Kind::Function, depth)),
            2 => format!("{list}.filter((value) => value > {})", self.parenthesized()),
            3 => format!("[...{list}].sort(ascending)"),
            4 => format!("{list}.slice({})", self.random.below(3)),
            5 => format!("{list}.concat({})", self.expression(Kind::Numbers, depth)),
            _ => format!("[...{}.values()]", self.leaf(Kind::Table, depth)),
        }
    }

    fn texts(&mut self, depth: u32) -> String {
        match self.random.below(4) {
            0 => format!("{}.split({})", self.expression(Kind::Text, depth), self.leaf(Kind::Text, depth)),
            1 => format!("{}.map((value) => String(value))", self.expression(Kind::Numbers, depth)),
            2 => format!("[...{}.keys()]", self.leaf(Kind::Table, depth)),
            _ => format!("[{}, ...{}]", self.expression(Kind::Text, depth), self.expression(Kind::Texts, depth)),
        }
    }

    fn point(&mut self, depth: u32) -> String {
        if self.random.one_in(2) {
            let base = self.leaf(Kind::Point, depth);
            return format!("{{ ...{base}, x: {} }}", self.expression(Kind::Number, depth));
        }
        format!(
            "{{ x: {}, name: {}, inner: {} }}",
            self.expression(Kind::Number, depth),
            self.expression(Kind::Text, depth),
            self.leaf(Kind::Point, depth)
        )
    }

    /// The text that shows `value`, an expression of type `kind`.
    pub(super) fn text_of(value: &str, kind: Kind) -> String {
        match kind {
            Kind::Number
            | Kind::Byte
            | Kind::Integer
            | Kind::Word
            | Kind::Long
            | Kind::Size
            | Kind::Boolean
            | Kind::Either => format!("String({value})"),
            Kind::Text | Kind::Numbers | Kind::Texts | Kind::Pair | Kind::Point => format!("shown({value})"),
            Kind::Shape => format!("{value}.label"),
            Kind::Table | Kind::Marks => format!("shown([...{value}])"),
            Kind::Function => format!("String({value}(3))"),
        }
    }
}
