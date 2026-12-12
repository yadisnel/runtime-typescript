//! Module summaries (007 T020, FR-009): a module's summary is its exported interface and its hash; a change inside
//! a function body keeps the summary, so the modules that import it are not checked again, and a change of an
//! exported signature changes it, so they are.

use rtc_types::summary::{affected, summaries};
use rtc_types::{File, check};

const SHAPES: &str = "export function area(r: number): number {\n  return r * r;\n}\nexport const unit = 1;\n";
const MAIN: &str = "import { area } from \"./shapes\";\nexport const a = area(2);\n";
const OTHER: &str = "export const other = 3;\n";

fn program(shapes: &str) -> Vec<rtc_types::summary::Summary> {
    let files = [
        File { name: "shapes.ts", text: shapes },
        File { name: "main.ts", text: MAIN },
        File { name: "other.ts", text: OTHER },
    ];
    summaries(&check(&files).program)
}

#[test]
fn a_summary_lists_the_exports_with_their_types() {
    let summaries = program(SHAPES);
    let shapes = &summaries[0];
    assert_eq!(shapes.file, 0);
    assert_eq!(
        shapes.exports,
        [("area".to_owned(), "(r: number) => number".to_owned()), ("unit".to_owned(), "1".to_owned())]
    );
    assert_eq!(summaries[1].imports, [0]);
}

#[test]
fn a_change_inside_a_body_rechecks_only_its_module() {
    let before = program(SHAPES);
    let after = program(&SHAPES.replace("r * r", "r * r + 0"));
    assert_eq!(before[0].hash, after[0].hash);
    assert_eq!(affected(&before, &after, &[0]), [0]);
}

#[test]
fn a_change_of_an_exported_signature_rechecks_its_importers() {
    let before = program(SHAPES);
    let after = program(&SHAPES.replace("(r: number): number", "(r: number): string").replace("r * r", "String(r)"));
    assert_ne!(before[0].hash, after[0].hash);
    assert_eq!(affected(&before, &after, &[0]), [0, 1]);
}

#[test]
fn an_importer_of_an_importer_is_rechecked_when_the_summary_it_reads_changes() {
    let files = |shapes: &str| {
        let files = [
            File { name: "shapes.ts", text: shapes },
            File { name: "main.ts", text: "import { area } from \"./shapes\";\nexport { area };\n" },
            File { name: "app.ts", text: "import { area } from \"./main\";\nexport const b = area(1);\n" },
        ];
        summaries(&check(&files).program)
    };
    let before = files(SHAPES);
    let after = files(&SHAPES.replace("(r: number): number", "(r: string): number").replace("r * r", "r.length"));
    assert_eq!(affected(&before, &after, &[0]), [0, 1, 2]);
}
