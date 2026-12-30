//! The places of the boxes of `tests/layout.txt` against those that Chrome 159 gives them. Each line of a case is a box
//! with its style and its rectangle from the corner of the first one, or text with how many lines it takes.

use crate::font::Fonts;
use crate::number::many;
use crate::tree::{Content, Placed, Tree};
use crate::{Element, Font, Kind, Node, build};

#[path = "../tests/support/cases.rs"]
mod cases;

use cases::{Case, elements, fonts, read};

const CASES: &str = include_str!("../tests/layout.txt");
/// Chrome counts in parts of 64 of a pixel, and writes two decimals.
const NEAR: f32 = 0.04;

fn flat<'p>(placed: &'p Placed, out: &mut Vec<&'p Placed>) {
    out.push(placed);
    placed.children.iter().for_each(|child| flat(child, out));
}

/// What differs in a case.
fn differences(name: &str, lines: &str) -> Vec<String> {
    let lines: Vec<(&str, &str)> = lines.lines().filter_map(|line| line.rsplit_once(" => ")).collect();
    let cases: Vec<Case<'_>> = lines.iter().map(|(line, _)| read(line)).collect();
    let numbers = |line: &str| line.split(' ').map(|number| number.parse().unwrap()).collect::<Vec<f32>>();
    let expected: Vec<Vec<f32>> = lines.iter().map(|(_, rect)| numbers(rect)).collect();
    let fonts = Fonts::new(&fonts()).unwrap();
    let Some(Node::Element(root)) = elements(&cases, 0).pop() else { panic!("{name}: the first line is a box") };
    let tree: Tree<'_, '_> = build::tree(&root, &fonts).unwrap();
    let placed = tree.placed([expected[0][2], expected[0][3]]);
    let mut boxes = Vec::new();
    flat(&placed, &mut boxes);
    assert_eq!(boxes.len(), cases.len(), "{name}");
    let one = |((placed, case), expected): ((&&Placed, &Case<'_>), &Vec<f32>)| {
        let found = match &tree.nodes[placed.node].content {
            Content::Text(paragraph) => vec![many(paragraph.lines(placed.rect[2], &fonts).len())],
            _ => placed.rect.to_vec(),
        };
        let is_near = found.iter().zip(expected).all(|(a, b)| (a - b).abs() < NEAR);
        (!is_near).then(|| format!("{name}: {}: {found:?}, not {expected:?}", case.text))
    };
    boxes.iter().zip(&cases).zip(&expected).filter_map(one).collect()
}

#[test]
fn boxes_are_where_chrome_puts_them() {
    let (mut wrong, mut count) = (Vec::new(), 0);
    for case in CASES.split("# ").skip(1) {
        let (name, lines) = case.split_once('\n').unwrap();
        count += lines.lines().count();
        wrong.extend(differences(name, lines));
    }
    assert!(count > 150, "{count}");
    assert!(wrong.is_empty(), "{} of {count}:\n{}", wrong.len(), wrong.join("\n"));
}
