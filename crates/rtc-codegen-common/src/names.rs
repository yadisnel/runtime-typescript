//! The names of the functions for a person. The IR names a function `path#Class.@get.label` or
//! `path#outer.@arrow@2`, where what starts with `@` is not in the source.

/// How a function appears in the stack of an error (`contracts/stack-format.md`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    /// Its name, without the module.
    pub text: String,
    /// Whether the compiler added it: the stack leaves it out.
    pub hidden: bool,
}

/// The code of a module, in a stack.
const MODULE: &str = "<module>";

/// The parts of a name between dots, except the dots inside its type arguments.
fn segments(name: &str) -> Vec<&str> {
    let (mut depth, mut start, mut before) = (0_u32, 0, ' ');
    let mut out = Vec::new();
    for (at, c) in name.char_indices() {
        match c {
            '<' => depth += 1,
            // The `>` of the arrow of a function type closes nothing.
            '>' if before != '=' => depth = depth.saturating_sub(1),
            '.' if depth == 0 => {
                out.push(&name[start..at]);
                start = at + 1;
            }
            _ => {}
        }
        before = c;
    }
    out.push(&name[start..]);
    out
}

/// A segment without the number that tells it from others of the same name, and that number, from 0.
fn numbered(segment: &str) -> (&str, u32) {
    let number = segment.rsplit_once('@').and_then(|(name, n)| Some((name, n.parse::<u32>().ok()?)));
    number.map_or((segment, 0), |(name, n)| (name, n.saturating_sub(1)))
}

/// The symbol of the function that the IR calls `name`, which is also its name in DWARF: `path::Class.get label`,
/// `path::outer::{closure#1}`. Two functions have two symbols. A name of the runtime is its own symbol.
#[must_use]
pub fn symbol(name: &str) -> String {
    let Some((path, function)) = name.split_once('#') else { return name.to_owned() };
    let mut out = path.to_owned();
    let mut separator = "::";
    for segment in segments(function) {
        let (word, number) = numbered(segment);
        let (before, text, after) = match word {
            "@arrow" => ("::", format!("{{closure#{number}}}"), "."),
            "@function" => ("::", format!("{{function#{number}}}"), "."),
            "@constructor" => (separator, "constructor".to_owned(), "."),
            "@get" | "@set" | "@static" => (separator, word[1..].to_owned(), " "),
            _ if word.starts_with('@') => (separator, format!("{{{}}}", &segment[1..]), "."),
            // A name with a space is not taken for a getter.
            _ if segment.contains(' ') && !segment.contains('<') => (separator, format!("{segment:?}"), "."),
            _ => (separator, segment.to_owned(), "."),
        };
        out.push_str(before);
        out.push_str(&text);
        separator = after;
    }
    out
}

/// How the function that the IR calls `name` appears in a stack.
#[must_use]
pub fn frame(name: &str) -> Frame {
    let function = name.split_once('#').map_or(name, |(_, function)| function);
    let mut words: Vec<&str> = Vec::new();
    let (mut prefix, mut hidden) = ("", false);
    for segment in segments(function) {
        let (word, _) = numbered(segment);
        match word {
            "@arrow" | "@function" => {
                words.clear();
                hidden = false;
            }
            "@init" => words.push(MODULE),
            "@constructor" => prefix = "new ",
            "@get" => prefix = "get ",
            "@set" => prefix = "set ",
            // The code of an `async` function is in the one that goes on after its waits, and a function of the library
            // may have a version for requests.
            "@static" | "@resume" | "@placed" | "@brief" | "@request" => {}
            _ if word.starts_with('@') => hidden = true,
            _ => {
                // A method of an object that a module writes, such as its default export, is known by its own name.
                words.retain(|word| *word != MODULE);
                words.push(word.split_once('<').map_or(word, |(word, _)| word));
            }
        }
    }
    let text = if words.is_empty() { "<anonymous>".to_owned() } else { format!("{prefix}{}", words.join(".")) };
    Frame { text, hidden }
}

#[cfg(test)]
mod tests {
    use super::{frame, symbol};

    /// The name in the IR, the symbol, the text of the frame and whether it is hidden.
    const NAMES: [(&str, &str, &str, bool); 26] = [
        ("src/routes/users.ts#GET", "src/routes/users.ts::GET", "GET", false),
        ("main.ts#run.@arrow", "main.ts::run::{closure#0}", "<anonymous>", false),
        ("main.ts#run.@arrow@2", "main.ts::run::{closure#1}", "<anonymous>", false),
        ("main.ts#run.@arrow.@arrow", "main.ts::run::{closure#0}::{closure#0}", "<anonymous>", false),
        ("main.ts#run.@arrow.inner", "main.ts::run::{closure#0}.inner", "inner", false),
        ("main.ts#run.@function", "main.ts::run::{function#0}", "<anonymous>", false),
        ("main.ts#@arrow", "main.ts::{closure#0}", "<anonymous>", false),
        ("main.ts#@init", "main.ts::{init}", "<module>", false),
        ("main.ts#@init.fetch", "main.ts::{init}.fetch", "fetch", false),
        ("main.ts#Base.join", "main.ts::Base.join", "Base.join", false),
        ("main.ts#Base.#secret", "main.ts::Base.#secret", "Base.#secret", false),
        ("main.ts#Base.@constructor", "main.ts::Base.constructor", "new Base", false),
        ("main.ts#Base.@get.label", "main.ts::Base.get label", "get Base.label", false),
        ("main.ts#Base.@static.@set.label", "main.ts::Base.static set label", "set Base.label", false),
        ("main.ts#Base.@static.make", "main.ts::Base.static make", "Base.make", false),
        ("main.ts#Derived.run.@as.Base", "main.ts::Derived.run.{as}.Base", "Derived.run.Base", true),
        ("main.ts#@adapter.3", "main.ts::{adapter}.3", "3", true),
        ("main.ts#load.@resume", "main.ts::load.{resume}", "load", false),
        ("main.ts#read.@placed", "main.ts::read.{placed}", "read", false),
        ("main.ts#read.@brief@3.@placed", "main.ts::read.{brief@3}.{placed}", "read", false),
        ("main.ts#pick<number>.@request", "main.ts::pick<number>.{request}", "pick", false),
        ("main.ts#pick.@overloads", "main.ts::pick.{overloads}", "pick", true),
        ("main.ts#helper@2.@value", "main.ts::helper@2.{value}", "helper", true),
        ("main.ts#Box.@static.of<string>", "main.ts::Box.static of<string>", "Box.of", false),
        (
            "main.ts#Box<() => a.B<{ s: string; }>>.map<c.D>",
            "main.ts::Box<() => a.B<{ s: string; }>>.map<c.D>",
            "Box.map",
            false,
        ),
        ("main.ts#Odd.get label", "main.ts::Odd.\"get label\"", "Odd.get label", false),
    ];

    #[test]
    fn a_function_has_its_name_in_typescript() {
        for (name, expected, text, hidden) in NAMES {
            assert_eq!(symbol(name), expected);
            let frame = frame(name);
            assert_eq!((&*frame.text, frame.hidden), (text, hidden), "{name}");
        }
        assert_eq!(symbol("rt_throw"), "rt_throw");
    }

    #[test]
    fn two_functions_have_two_symbols() {
        let symbols: std::collections::HashSet<String> = NAMES.iter().map(|(name, ..)| symbol(name)).collect();
        assert_eq!(symbols.len(), NAMES.len());
    }
}
