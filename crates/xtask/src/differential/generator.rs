//! Random programs inside the strict subset (`contracts/generator.md`). The same seed gives the same
//! program in every machine.
//!
//! Every expression is made for a type, from the variables that are there, so a program is well typed as it is written.
//! Some functions keep the official compiler from proving something of a value: a literal goes through `n`, `s` or `b`
//! where it is compared, a union comes from `either` and a class is asked by `isSquare`.

use std::fmt::Write as _;

mod expressions;
mod statements;

/// How deep an expression goes.
const MAX_DEPTH: u32 = 6;
/// How many statements a program has.
const MAX_STATEMENTS: u32 = 200;

/// What every program starts with. `print` is the only one that writes.
const START: &str = r"function print(text: string): void {
  console.log(text);
}

function n(value: number): number {
  return value;
}

function s(value: string): string {
  return value;
}

function b(value: boolean): boolean {
  return value;
}

function ascending(x: number, y: number): number {
  if (Number.isNaN(x) || Number.isNaN(y)) {
    return Number(Number.isNaN(x)) - Number(Number.isNaN(y));
  }
  return x - y;
}

function either(first: boolean, value: number, text: string): number | string {
  return first ? value : text;
}

function maybe(is: boolean, value: Point): Point | undefined {
  return is ? value : undefined;
}

function shown(value: unknown): string {
  return JSON.stringify(value);
}

interface Point {
  readonly x: number;
  readonly name: string;
  readonly inner?: Point;
}

class Shape {
  protected size: number;

  constructor(size: number) {
    this.size = size;
  }

  area(by: number): number {
    return this.size * by;
  }

  grow(by: number): number {
    this.size += by;
    return this.size;
  }

  get label(): string {
    return `shape ${this.size}`;
  }
}

class Square extends Shape {
  static made = 0;
  readonly #side: number;

  constructor(side: number) {
    super(side * 2);
    this.#side = side;
    Square.made += 1;
  }

  override area(by: number): number {
    return super.area(by) + this.#side;
  }
}

class Circle extends Shape {
  override get label(): string {
    return `circle ${super.label}`;
  }
}

function isSquare(value: Shape): boolean {
  return value instanceof Square;
}
";

/// The types of the values of a program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Number,
    Byte,
    Integer,
    Word,
    Long,
    Size,
    Text,
    Boolean,
    Numbers,
    Texts,
    Pair,
    Point,
    Shape,
    Either,
    Table,
    Marks,
    Function,
}

impl Kind {
    const ALL: [Self; 17] = [
        Self::Number,
        Self::Byte,
        Self::Integer,
        Self::Word,
        Self::Long,
        Self::Size,
        Self::Text,
        Self::Boolean,
        Self::Numbers,
        Self::Texts,
        Self::Pair,
        Self::Point,
        Self::Shape,
        Self::Either,
        Self::Table,
        Self::Marks,
        Self::Function,
    ];

    /// The type as the program writes it.
    const fn name(self) -> &'static str {
        match self {
            Self::Number => "number",
            Self::Byte => "u8",
            Self::Integer => "i32",
            Self::Word => "u32",
            Self::Long => "i64",
            Self::Size => "u64",
            Self::Text => "string",
            Self::Boolean => "boolean",
            Self::Numbers => "number[]",
            Self::Texts => "string[]",
            Self::Pair => "[number, string]",
            Self::Point => "Point",
            Self::Shape => "Shape",
            Self::Either => "number | string",
            Self::Table => "Map<string, number>",
            Self::Marks => "Set<number>",
            Self::Function => "(value: number) => number",
        }
    }

    /// For an integer type, a limit that its values stay under, and whether they may be under 0. The product of two
    /// values is in the range of the type, and under 2^53, where the numbers of JavaScript are exact.
    const fn limit(self) -> Option<(u32, bool)> {
        match self {
            Self::Byte => Some((12, false)),
            Self::Integer => Some((1000, true)),
            Self::Word => Some((60_000, false)),
            Self::Long => Some((90_000_000, true)),
            Self::Size => Some((90_000_000, false)),
            _ => None,
        }
    }
}

/// The generator `SplitMix64`.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    /// A number under `end`.
    fn below(&mut self, end: u32) -> u32 {
        // The remainder is under a `u32`.
        u32::try_from(self.next() % u64::from(end.max(1))).unwrap_or_default()
    }

    /// Whether one time of `times` came out.
    fn one_in(&mut self, times: u32) -> bool {
        self.below(times) == 0
    }

    /// One of `list`, which has some.
    fn one<'l, T: ?Sized>(&mut self, list: &[&'l T]) -> &'l T {
        list[self.below(u32::try_from(list.len()).unwrap_or(u32::MAX)) as usize]
    }
}

/// A variable that the code can read.
#[derive(Clone, Debug)]
struct Variable {
    name: String,
    kind: Kind,
    /// Whether the code may assign it.
    changes: bool,
}

/// A function of the program: its parameters are numbers and texts, and what it gives.
#[derive(Clone, Debug)]
struct Declared {
    name: String,
    parameters: Vec<Kind>,
    result: Kind,
    is_async: bool,
}

/// The program that is being written.
struct Writer {
    random: Random,
    out: String,
    indent: usize,
    /// How many statements are left.
    left: u32,
    /// How many names were given.
    names: u32,
    scope: Vec<Variable>,
    functions: Vec<Declared>,
    /// Whether the code is in an `async` function.
    waits: bool,
    /// How many loops the code is in.
    loops: u32,
}

impl Writer {
    fn line(&mut self, text: &str) {
        let _ = writeln!(self.out, "{}{text}", "  ".repeat(self.indent));
    }

    fn name(&mut self, start: &str) -> String {
        self.names += 1;
        format!("{start}{}", self.names)
    }

    fn kind(&mut self) -> Kind {
        *self.random.one(&Kind::ALL.each_ref())
    }

    /// Writes a function with a few statements.
    fn function(&mut self, is_async: bool) {
        let name = self.name(if is_async { "later" } else { "f" });
        let parameters: Vec<Variable> = (0..self.random.below(4))
            .map(|_| Variable { name: self.name("p"), kind: self.kind(), changes: false })
            .collect();
        let result = self.kind();
        let list = parameters.iter().map(|one| format!("{}: {}", one.name, one.kind.name())).collect::<Vec<_>>();
        let (word, returned) =
            if is_async { ("async ", format!("Promise<{}>", result.name())) } else { ("", result.name().to_owned()) };
        self.line("");
        self.line(&format!("{word}function {name}({}): {returned} {{", list.join(", ")));
        let kinds = parameters.iter().map(|one| one.kind).collect();
        let outer = (std::mem::replace(&mut self.scope, parameters), self.waits, self.loops);
        (self.waits, self.loops) = (is_async, 0);
        self.indent += 1;
        let count = 1 + self.random.below(6);
        self.statements(count);
        if self.random.one_in(3) {
            let test = self.test(2);
            let value = self.expression(result, 2);
            self.line(&format!("if ({test}) {{"));
            self.line(&format!("  return {value};"));
            self.line("}");
        }
        let value = self.expression(result, 0);
        self.line(&format!("return {value};"));
        self.indent -= 1;
        self.line("}");
        (self.scope, self.waits, self.loops) = outer;
        self.functions.push(Declared { name, parameters: kinds, result, is_async });
    }

    /// Writes the function `main`, which prints every variable at its end.
    fn main(&mut self) {
        self.line("");
        self.line("async function main(): Promise<void> {");
        self.indent += 1;
        self.waits = true;
        while self.left > 0 {
            self.statements(8);
        }
        for variable in self.scope.clone() {
            let text = Self::text_of(&variable.name, variable.kind);
            self.line(&format!("print(`{} = ${{{text}}}`);", variable.name));
        }
        self.indent -= 1;
        self.line("}");
        self.line("");
        self.line("await main();");
    }
}

/// The program of `seed`.
#[must_use]
pub fn program(seed: u64) -> String {
    let mut random = Random(seed);
    let functions = 2 + random.below(5);
    // A program has from a tenth of the statements to all of them.
    let left = MAX_STATEMENTS / 10 + random.below(MAX_STATEMENTS * 9 / 10);
    let mut writer = Writer {
        random,
        out: START.to_owned(),
        indent: 0,
        left,
        names: 0,
        scope: Vec::new(),
        functions: Vec::new(),
        waits: false,
        loops: 0,
    };
    for number in 0..functions {
        writer.function(number % 3 == 2);
    }
    writer.main();
    writer.out
}
