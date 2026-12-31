//! Where the code of a module of the browser comes from.

use rtc_client::{Client, Code};

use crate::support::client;

/// The file and the text from the place that the code of `module` at `marker` comes from.
fn written<'f>(module: &Code, marker: &str, files: &[(&str, &'f str)]) -> (usize, &'f str) {
    let at = module.text.find(marker).unwrap_or_else(|| panic!("no {marker} in {}", module.text));
    let before = &module.text[..at];
    let line = u32::try_from(before.matches('\n').count()).expect("a line");
    let last = before.rsplit('\n').next().unwrap_or_default();
    let column = u32::try_from(last.encode_utf16().count()).expect("a column");
    let is_before = |place: &&rtc_client::Mapping| (place.line, place.column) <= (line, column);
    let place = module.mappings.iter().take_while(is_before).last().expect("a place");
    assert_eq!(place.line, line, "{marker} has no place in its line");
    (place.file, &files[place.file].1[usize::try_from(place.offset).expect("an offset")..])
}

fn module<'c>(client: &'c Client, name: &str) -> &'c Code {
    client.modules.iter().find(|module| module.name == name).expect("a module")
}

#[test]
fn the_code_of_an_island_says_where_it_was_written() {
    let code = "interface Price { value: number }\n\
                const title = \"é😀\";\n\
                export function f(price: Price | null): string {\n\
                \x20 if (price === null) {\n\
                \x20   throw new TypeError(\"none\");\n\
                \x20 }\n\
                \x20 return title + price.value.toFixed(2);\n\
                }\n";
    let files = [("main.ts", code)];
    for is_release in [false, true] {
        let made = client(&files, &["f"], is_release);
        let own = module(&made, "main.js");
        for (marker, expected) in
            [("new TypeError", "new TypeError"), ("toFixed", "toFixed(2)"), ("\"none\"", "\"none\"")]
        {
            let (file, text) = written(own, marker, &files);
            assert_eq!(file, 0);
            assert!(text.starts_with(expected), "{marker} is of {text:?} in {}", own.text);
        }
        let mut places: Vec<_> = own.mappings.iter().map(|place| (place.line, place.column)).collect();
        places.dedup();
        assert_eq!(places.len(), own.mappings.len(), "a place says once where it comes from");
        assert!(places.is_sorted());
        let runtime = made.modules.iter().filter(|module| module.name != "main.js");
        assert!(runtime.into_iter().all(|module| module.mappings.is_empty()), "the runtime is not of the program");
    }
}

/// The text is written with the short names, so its places count with them.
#[test]
fn the_short_names_of_the_private_fields_move_no_place() {
    let code = "class Account {\n\
                \x20 #availableBalance = 10;\n\
                \x20 #countOfPayments = 0;\n\
                \x20 pay(sum: number): number {\n\
                \x20   if (sum > this.#availableBalance) { throw new RangeError(\"spent\"); }\n\
                \x20   this.#availableBalance -= sum;\n\
                \x20   this.#countOfPayments += 1;\n\
                \x20   return Math.max(this.#availableBalance, this.#countOfPayments);\n\
                \x20 }\n\
                }\n\
                export function f(sum: number): number { return new Account().pay(sum); }\n";
    let files = [("main.ts", code)];
    for is_release in [false, true] {
        let made = client(&files, &["f"], is_release);
        let own = module(&made, "main.js");
        assert_eq!(own.text.contains("#availableBalance"), !is_release, "{}", own.text);
        for marker in ["new RangeError(\"spent\")", "Math.max(this.#"] {
            let (_, text) = written(own, marker, &files);
            assert!(text.starts_with(marker), "{marker} is of {text:?} in {}", own.text);
        }
    }
}

/// Modules that import each other are one for the browser, and the places of each one count from its own start.
#[test]
fn a_module_of_several_files_tells_them_apart() {
    let files = [
        (
            "main.ts",
            "import { other } from \"./other.ts\";\n\
             export function f(n: number): number { if (n < 0) { throw new RangeError(\"main\"); } return other(n); }\n",
        ),
        (
            "other.ts",
            "// A longer start than the one of the other file, so that no place is the same in both of them.\n\
             import { f } from \"./main.ts\";\n\
             export function other(n: number): number {\n\
             \x20 if (n > 9) { throw new RangeError(\"other\"); }\n\
             \x20 return n === 0 ? 0 : f(n - 1);\n\
             }\n",
        ),
    ];
    for is_release in [false, true] {
        let made = client(&files, &["f"], is_release);
        let own = made.modules.iter().find(|module| !module.mappings.is_empty()).expect("the module of both");
        for (position, name) in ["main", "other"].into_iter().enumerate() {
            let marker = format!("new RangeError(\"{name}\")");
            let (file, text) = written(own, &marker, &files);
            assert_eq!(file, position, "{}", own.text);
            assert!(text.starts_with(&marker), "{marker} is of {text:?} in {}", own.text);
        }
    }
}
