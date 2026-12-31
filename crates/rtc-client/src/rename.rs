//! Gives each variable of a module its last name: a short one in a release build, and in a development build its own, or one
//! like it when another variable that the code sees has it.

use std::collections::{HashMap, HashSet};

use rtc_swc::ast::{Ident, Module};

use crate::names::{Names, binding, walk};

/// What JavaScript, or a module, does not take as the name of a variable.
const RESERVED: [&str; 50] = [
    "arguments",
    "as",
    "async",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "eval",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "from",
    "function",
    "get",
    "if",
    "implements",
    "import",
    "in",
    "instanceof",
    "interface",
    "let",
    "new",
    "null",
    "of",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "set",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "undefined",
];
/// The ones that are longer to write above, which end a list of words in the same way.
const RESERVED_LAST: [&str; 5] = ["var", "void", "while", "with", "yield"];
const FIRST: &[u8] = b"etnriaoscludfpmhgvybxwkqjzETNRIAOSCLUDFPMHGVYBXWKQJZ_$";
const DIGITS: &[u8] = b"0123456789";

/// Names the variables of `module`. `imported` are those that it takes from other modules, each with its name there.
pub(crate) fn rename(module: &mut Module, imported: &[(u32, &str)], is_short: bool) -> HashMap<u32, String> {
    let mut reader = Reader { uses: vec![HashMap::new()], open: vec![0], globals: HashSet::new() };
    walk(module, &mut reader);
    let mut writer = Writer { uses: reader.uses, at: 0, globals: reader.globals, names: HashMap::new(), is_short };
    let outside: Vec<Ident> = imported.iter().map(|(number, name)| variable(*number, name)).collect();
    writer.name(0, &outside);
    walk(module, &mut writer);
    writer.names
}

fn variable(number: u32, name: &str) -> Ident {
    let ctxt = rtc_swc::common::SyntaxContext::of_binding(number);
    Ident { ctxt, ..crate::tree::ident(name) }
}

/// Counts how many times each scope, and those inside, names each variable. The first one is around the module.
struct Reader {
    uses: Vec<HashMap<u32, u32>>,
    open: Vec<usize>,
    /// The names of the browser that the module uses.
    globals: HashSet<String>,
}

impl Names for Reader {
    fn open(&mut self, _declared: &[Ident]) {
        self.open.push(self.uses.len());
        self.uses.push(HashMap::new());
    }

    fn close(&mut self) {
        self.open.pop();
    }

    fn ident(&mut self, name: &mut Ident) {
        if binding(name) == 0 {
            self.globals.insert(name.sym.to_string());
            return;
        }
        for scope in &self.open {
            *self.uses[*scope].entry(binding(name)).or_default() += 1;
        }
    }
}

struct Writer {
    uses: Vec<HashMap<u32, u32>>,
    /// The scope that was opened last.
    at: usize,
    globals: HashSet<String>,
    names: HashMap<u32, String>,
    is_short: bool,
}

impl Writer {
    /// Names the variables that the scope `at` declares.
    fn name(&mut self, at: usize, declared: &[Ident]) {
        let uses = &self.uses[at];
        // What the scope names of the ones around it keeps its name.
        let mut taken: HashSet<String> = uses.keys().filter_map(|number| self.names.get(number).cloned()).collect();
        let mut order: Vec<&Ident> = declared.iter().filter(|name| !self.names.contains_key(&binding(name))).collect();
        if self.is_short {
            order.sort_by_key(|name| std::cmp::Reverse(uses.get(&binding(name)).copied().unwrap_or_default()));
        }
        let mut short = (0..).map(short);
        for name in order {
            if self.names.contains_key(&binding(name)) {
                continue;
            }
            let is_free = |text: &String| !taken.contains(text) && !self.globals.contains(text) && !is_reserved(text);
            let found = if self.is_short { short.find(is_free) } else { alike(&name.sym).find(is_free) };
            let found = found.unwrap_or_default();
            taken.insert(found.clone());
            self.names.insert(binding(name), found);
        }
    }
}

impl Names for Writer {
    fn open(&mut self, declared: &[Ident]) {
        self.at += 1;
        self.name(self.at, declared);
    }

    fn ident(&mut self, name: &mut Ident) {
        if let Some(text) = self.names.get(&binding(name)) {
            name.sym = text.as_str().into();
        }
    }
}

fn is_reserved(text: &str) -> bool {
    RESERVED.contains(&text) || RESERVED_LAST.contains(&text)
}

/// The short name in place `at`.
pub(crate) fn short(at: usize) -> String {
    let mut out = String::from(char::from(FIRST[at % FIRST.len()]));
    let mut rest = at / FIRST.len();
    while rest > 0 {
        let all = FIRST.len() + DIGITS.len();
        let place = (rest - 1) % all;
        out.push(char::from(if place < FIRST.len() { FIRST[place] } else { DIGITS[place - FIRST.len()] }));
        rest = (rest - 1) / all;
    }
    out
}

/// `name`, and the names like it.
fn alike(name: &str) -> impl Iterator<Item = String> {
    let plain = name.trim_start_matches('@');
    let is_number = plain.starts_with(|c: char| c.is_ascii_digit());
    let base = if is_number { format!("_{plain}") } else { plain.to_owned() };
    let first = base.clone();
    [first].into_iter().chain((1..).map(move |n: u32| format!("{base}_{n}")))
}
