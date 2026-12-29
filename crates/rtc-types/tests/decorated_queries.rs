//! The types of the rows of the queries in a class with decorators, whose text the checker writes again (003 FR-020,
//! 036 FR-014).

use std::collections::HashMap;

use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::{Checked, File, Linked, QueryRows, check_queried};

const TEXT: &str = "declare function sql<T = unknown>(text: TemplateStringsArray): T;
function seen(_value: unknown, _context: ClassMethodDecoratorContext): void {}
export class Users {
  @seen count(): number {
    return sql`SELECT count(*) AS total FROM users`.total;
  }
}
";

fn checked(rows: &QueryRows) -> Checked {
    let file = File { name: "main.ts", text: TEXT };
    let module = parse_file(TEXT.as_bytes(), FileKind::Ts).program;
    check_queried(vec![Linked { file, module, imports: HashMap::new() }], "", None, rows)
}

#[test]
fn a_query_in_a_decorated_class_has_the_type_of_its_rows() {
    let start = u32::try_from(TEXT.find("sql`").expect("the query")).expect("a short text");
    let found = checked(&HashMap::from([((0, start), "{ total: number }".to_owned())]));
    assert_eq!(found.diagnostics, []);
    assert_eq!(found.program.refused, None);
    assert!(found.link().program.rewritten.contains_key(&0), "the class is written again");
}

#[test]
fn without_them_the_program_has_an_error() {
    assert_eq!(checked(&QueryRows::new()).diagnostics.len(), 1);
}
