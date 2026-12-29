//! The parser of the text format (009 FR-002, `contracts/ir-text-format.md`).

use crate::func::{
    Block, Declaration, Field, Function, Global, InlinedCall, Local, Module, Param, RuntimeFunction, Shape, Slot, Span,
    Suspends, Vtable,
};
use crate::inst::{BlockId, Edge, Inst, JsNumber, Region, Value};
pub use crate::lexer::ParseError;
use crate::lexer::{Token, tokens};
use crate::types::{RECEIVER, REST, SIMPLE_TYPES, Signature, Type};

pub(crate) type Parsed<T> = Result<T, ParseError>;

/// The module `text` describes.
///
/// # Errors
///
/// The first place where the text is not the one of a module, with its line.
pub fn parse(text: &str) -> Result<Module, ParseError> {
    let mut parser = Parser { tokens: tokens(text)?, position: 0, module: Module::default() };
    parser.keyword("module")?;
    parser.module.name = parser.name()?;
    while *parser.peek() != Token::End {
        parser.declaration()?;
    }
    Ok(parser.module)
}

/// The state of the parser.
pub(crate) struct Parser {
    tokens: Vec<(Token, u32)>,
    position: usize,
    module: Module,
}

impl Parser {
    pub(crate) fn peek(&self) -> &Token {
        &self.tokens[self.position].0
    }

    /// The next token; the end stays the next one.
    fn next(&mut self) -> Token {
        let token = self.peek().clone();
        if token != Token::End {
            self.position += 1;
        }
        token
    }

    /// An error at the token before the current one, the last one read.
    pub(crate) fn error<T>(&self, message: impl Into<String>) -> Parsed<T> {
        let line = self.tokens[self.position.saturating_sub(1)].1;
        Err(ParseError { line, message: message.into() })
    }

    /// Reads `token` when it is the next one.
    fn eat(&mut self, token: &Token) -> bool {
        let found = self.peek() == token;
        if found {
            self.position += 1;
        }
        found
    }

    pub(crate) fn eat_punct(&mut self, c: char) -> bool {
        self.eat(&Token::Punct(c))
    }

    pub(crate) fn eat_word(&mut self, word: &str) -> bool {
        self.eat(&Token::Word(word.to_owned()))
    }

    pub(crate) fn punct(&mut self, c: char) -> Parsed<()> {
        self.expect(&Token::Punct(c))
    }

    fn keyword(&mut self, word: &str) -> Parsed<()> {
        self.expect(&Token::Word(word.to_owned()))
    }

    fn expect(&mut self, token: &Token) -> Parsed<()> {
        let found = self.next();
        if found == *token { Ok(()) } else { self.error(format!("expected {token}, found {found}")) }
    }

    pub(crate) fn word(&mut self) -> Parsed<String> {
        match self.next() {
            Token::Word(word) => Ok(word),
            other => self.error(format!("expected a word, found {other}")),
        }
    }

    /// A text between quotes.
    pub(crate) fn string(&mut self) -> Parsed<crate::text::Wtf8> {
        match self.next() {
            Token::Quoted(text) => Ok(text),
            other => self.error(format!("expected a string, found {other}")),
        }
    }

    /// A name, bare or between quotes.
    pub(crate) fn name(&mut self) -> Parsed<String> {
        match self.next() {
            Token::Word(word) => Ok(word),
            Token::Quoted(text) => String::from_utf8(text.as_bytes().to_vec())
                .or_else(|_| self.error("a name cannot hold a lone surrogate")),
            other => self.error(format!("expected a name, found {other}")),
        }
    }

    /// `@name`.
    pub(crate) fn symbol(&mut self) -> Parsed<String> {
        self.punct('@')?;
        self.name()
    }

    /// A number read from a word.
    pub(crate) fn number<T: std::str::FromStr>(&mut self) -> Parsed<T> {
        let word = self.word()?;
        word.parse().or_else(|_| self.error(format!("`{word}` is not a number in range")))
    }

    /// The number after `prefix` in a word such as `v3` or `block2`.
    fn prefixed(&mut self, prefix: &str, what: &str) -> Parsed<u32> {
        let found = self.next();
        match number_after(&found, prefix) {
            Some(number) => Ok(number),
            None => self.error(format!("expected {what}, found {found}")),
        }
    }

    pub(crate) fn value(&mut self) -> Parsed<Value> {
        self.prefixed("v", "a value").map(Value)
    }

    /// A value, when the next token is one.
    fn optional_value(&mut self) -> Option<Value> {
        let value = number_after(self.peek(), "v").map(Value)?;
        self.position += 1;
        Some(value)
    }

    /// The value of a `return`, when it has one: the value that starts the next instruction is before a `=`.
    pub(crate) fn returned_value(&mut self) -> Option<Value> {
        let next = self.tokens.get(self.position + 1).map(|(token, _)| token);
        if next == Some(&Token::Punct('=')) { None } else { self.optional_value() }
    }

    /// `, value`, when it follows.
    pub(crate) fn tail_value(&mut self) -> Parsed<Option<Value>> {
        if self.eat_punct(',') { self.value().map(Some) } else { Ok(None) }
    }

    /// Items separated by commas up to `close`, which is read too.
    pub(crate) fn list<T>(&mut self, close: char, mut item: impl FnMut(&mut Self) -> Parsed<T>) -> Parsed<Vec<T>> {
        let mut out = Vec::new();
        if self.eat_punct(close) {
            return Ok(out);
        }
        loop {
            out.push(item(self)?);
            if self.eat_punct(close) {
                return Ok(out);
            }
            self.punct(',')?;
        }
    }

    pub(crate) fn args(&mut self) -> Parsed<Vec<Value>> {
        self.punct('(')?;
        self.list(')', Self::value)
    }

    pub(crate) fn edge(&mut self) -> Parsed<Edge> {
        let block = BlockId(self.prefixed("block", "a block")?);
        let args = if *self.peek() == Token::Punct('(') { self.args()? } else { Vec::new() };
        Ok(Edge { block, args })
    }

    pub(crate) fn ty(&mut self) -> Parsed<Type> {
        let word = self.word()?;
        self.ty_named(&word)
    }

    /// The type that starts with `word`, already read.
    pub(crate) fn ty_named(&mut self, word: &str) -> Parsed<Type> {
        if let Some((_, ty)) = SIMPLE_TYPES.iter().find(|(text, _)| *text == word) {
            return Ok(ty.clone());
        }
        if !["struct", "union", "array", "promise", "closure"].contains(&word) {
            return self.error(format!("`{word}` is not a type"));
        }
        self.punct('<')?;
        let ty = match word {
            "struct" => Type::Struct(self.number()?),
            "union" => Type::Union(self.number()?),
            "array" => Type::array(self.ty()?),
            "promise" => Type::promise(self.ty()?),
            _ => Type::Closure(Box::new(self.signature()?)),
        };
        self.punct('>')?;
        Ok(ty)
    }

    fn signature(&mut self) -> Parsed<Signature> {
        self.punct('(')?;
        let (mut rest, mut receiver, mut count) = (false, false, 0);
        let params = self.list(')', |parser| {
            if rest {
                return parser.error("the rest parameter is the last one");
            }
            let word = parser.word()?;
            count += 1;
            rest = word == REST;
            if word == RECEIVER {
                receiver = true;
                return if count == 1 { parser.ty() } else { parser.error("the parameter `this` is the first one") };
            }
            if rest { parser.ty() } else { parser.ty_named(&word) }
        })?;
        if rest && !matches!(params.last(), Some(Type::Array(_))) {
            return self.error("the rest parameter is not an array");
        }
        self.expect(&Token::Arrow)?;
        Ok(Signature::new(params, self.ty()?).with_rest(rest).with_receiver(receiver))
    }

    fn declaration(&mut self) -> Parsed<()> {
        let word = self.word()?;
        match word.as_str() {
            "file" => {
                let file = self.name()?;
                self.module.files.push(file);
            }
            "shape" => {
                self.index(self.module.shapes.len())?;
                let shape = self.shape()?;
                self.module.shapes.push(shape);
            }
            "union" => {
                self.index(self.module.unions.len())?;
                let members = self.union()?;
                self.module.unions.push(members);
            }
            "vtable" => {
                self.index(self.module.vtables.len())?;
                let vtable = self.vtable()?;
                self.module.vtables.push(vtable);
            }
            "constant" => {
                self.index(self.module.constants.len())?;
                let constant = self.constant()?;
                self.module.constants.push(constant);
            }
            "global" => {
                self.index(self.module.globals.len())?;
                let global = self.global()?;
                self.module.globals.push(global);
            }
            _ => return self.callable(&word),
        }
        Ok(())
    }

    /// The declaration of something with a signature, whose keyword is `word`.
    fn callable(&mut self, word: &str) -> Parsed<()> {
        match word {
            "declare" => {
                let declaration = Declaration { name: self.symbol()?, signature: self.signature()? };
                self.module.declarations.push(declaration);
            }
            "runtime" => {
                let function = RuntimeFunction {
                    name: self.name()?,
                    signature: self.signature()?,
                    safepoint: self.eat_word("safepoint"),
                    nothrow: self.eat_word("nothrow"),
                };
                self.module.runtime.push(function);
            }
            "fn" => {
                let function = self.function()?;
                self.module.functions.push(function);
            }
            _ => return self.error(format!("`{word}` does not start a declaration")),
        }
        Ok(())
    }

    /// The index of a declaration, which must be the next one of its table.
    fn index(&mut self, next: usize) -> Parsed<()> {
        let index: usize = self.number()?;
        if index == next { Ok(()) } else { self.error(format!("expected the index {next}, found {index}")) }
    }

    /// The index after `word`, when `word` follows.
    fn optional_index(&mut self, word: &str) -> Parsed<Option<u32>> {
        if self.eat_word(word) { self.number().map(Some) } else { Ok(None) }
    }

    fn shape(&mut self) -> Parsed<Shape> {
        let name = self.name()?;
        let extends = self.optional_index("extends")?;
        let vtable = self.optional_index("vtable")?;
        self.punct('{')?;
        let fields = self.list('}', |p| {
            let name = p.name()?;
            let optional = p.eat_punct('?');
            p.punct(':')?;
            Ok(Field { name, ty: p.ty()?, optional })
        })?;
        Ok(Shape { name, extends, vtable, fields })
    }

    fn union(&mut self) -> Parsed<Vec<Type>> {
        self.punct('=')?;
        let mut members = vec![self.ty()?];
        while self.eat_punct('|') {
            members.push(self.ty()?);
        }
        Ok(members)
    }

    fn vtable(&mut self) -> Parsed<Vtable> {
        let extends = self.optional_index("extends")?;
        self.punct('{')?;
        let slots = self.list('}', |p| {
            let (name, signature) = (p.name()?, p.signature()?);
            p.punct('=')?;
            let function = if p.eat_word("abstract") { None } else { Some(p.symbol()?) };
            Ok(Slot { name, signature, function })
        })?;
        Ok(Vtable { extends, slots })
    }

    fn global(&mut self) -> Parsed<Global> {
        let external = self.eat_word("extern");
        let name = self.symbol()?;
        self.punct(':')?;
        Ok(Global { name, ty: self.ty()?, external })
    }

    fn param(&mut self) -> Parsed<Param> {
        let value = self.value()?;
        self.punct(':')?;
        Ok(Param { value, ty: self.ty()? })
    }

    fn function(&mut self) -> Parsed<Function> {
        let name = self.symbol()?;
        self.punct('(')?;
        let params = self.list(')', Self::param)?;
        self.expect(&Token::Arrow)?;
        let ret = self.ty()?;
        let regions = [Region::Heap, Region::Arena];
        let promises = regions.map(Some).into_iter().chain([None]);
        let pairs = promises.flat_map(|promise| regions.map(|state| Suspends { promise, state }));
        let suspends = pairs.into_iter().find(|suspends| self.eat_word(&suspends.to_string()));
        self.keyword("span")?;
        let span = self.span(None)?;
        self.punct('{')?;
        let mut inlined = Vec::new();
        while self.eat_word("inlined") {
            let function = self.symbol()?;
            self.keyword("span")?;
            let span = self.span(None)?;
            self.keyword("at")?;
            inlined.push(InlinedCall { function, span, at: self.span(None)? });
        }
        let mut locals = Vec::new();
        while self.eat_word("local") {
            locals.push(self.local()?);
        }
        let mut blocks = Vec::new();
        let mut last = span;
        while !self.eat_punct('}') {
            let block = self.block(blocks.len(), span.file, &mut last)?;
            blocks.push(block);
        }
        Ok(Function { name, params, ret, suspends, span, inlined, locals, blocks })
    }

    /// A variable after `local`: its name, its value and the fields that lead to it.
    fn local(&mut self) -> Parsed<Local> {
        let (name, value) = (self.name()?, self.value()?);
        let mut path = Vec::new();
        while self.eat_punct(',') {
            path.push(self.number()?);
        }
        Ok(Local { name, value, path, call: self.inside()? })
    }

    /// The number of the inlined call after `in`; 0 without one.
    fn inside(&mut self) -> Parsed<u32> {
        self.optional_index("in").map(Option::unwrap_or_default)
    }

    /// The span between brackets after `span`; without a file it is in `file`.
    fn span(&mut self, file: Option<u32>) -> Parsed<Span> {
        self.punct('(')?;
        let first = self.name()?;
        self.punct(':')?;
        let second = self.number()?;
        let mut span = match file {
            Some(file) if *self.peek() != Token::Punct(':') => {
                let line = first.parse().or_else(|_| self.error(format!("`{first}` is not a line")))?;
                Span { file, line, column: second, call: 0 }
            }
            _ => {
                self.punct(':')?;
                Span { file: self.file(&first)?, line: second, column: self.number()?, call: 0 }
            }
        };
        span.call = self.inside()?;
        self.punct(')')?;
        Ok(span)
    }

    fn file(&self, name: &str) -> Parsed<u32> {
        match (0..).zip(&self.module.files).find(|(_, file)| *file == name) {
            Some((index, _)) => Ok(index),
            None => self.error(format!("the file `{name}` is not declared")),
        }
    }

    /// The block of number `number`; `last` is the span of the instruction before each one.
    fn block(&mut self, number: usize, file: u32, last: &mut Span) -> Parsed<Block> {
        let label = self.prefixed("block", "a block")?;
        if label as usize != number {
            return self.error(format!("expected block{number}, found block{label}"));
        }
        let params = if self.eat_punct('(') { self.list(')', Self::param)? } else { Vec::new() };
        self.punct(':')?;
        let mut insts = Vec::new();
        while *self.peek() != Token::Punct('}') && number_after(self.peek(), "block").is_none() {
            insts.push(self.inst(file, last)?);
        }
        Ok(Block { params, insts })
    }

    fn inst(&mut self, file: u32, last: &mut Span) -> Parsed<Inst> {
        let result = self.optional_value();
        if result.is_some() {
            self.punct('=')?;
        }
        let op = self.op()?;
        let unwind = if self.eat_word("unwind") { Some(self.edge()?) } else { None };
        let js = if self.eat_word("js") { Some(self.js()?) } else { None };
        if self.eat_word("span") {
            *last = self.span(Some(file))?;
        }
        Ok(Inst { result, op, unwind, js, span: *last })
    }

    fn js(&mut self) -> Parsed<JsNumber> {
        self.punct('(')?;
        let word = self.word()?;
        let js =
            JsNumber::from_name(&word).map_or_else(|| self.error(format!("`{word}` is not a JavaScript type")), Ok);
        self.punct(')')?;
        js
    }
}

/// The number after `prefix` in `token`, when it is a word made of both.
fn number_after(token: &Token, prefix: &str) -> Option<u32> {
    let Token::Word(word) = token else { return None };
    let digits = word.strip_prefix(prefix)?;
    if digits.starts_with('+') { None } else { digits.parse().ok() }
}
