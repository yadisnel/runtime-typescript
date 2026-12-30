//! The images of `scenes.txt` against those that Chrome 159 draws, without the smoothing that macOS adds to letters.
//! `RT_OG_SCENES` is a folder to write them in.

#[path = "support/cases.rs"]
mod cases;

use std::path::Path;

use cases::{Case, elements, fonts, read};
use rt_image::png;
use rt_std_og::{Element, Font, Kind, Node, Options, draw};

const SCENES: &str = include_str!("scenes.txt");
/// What the edges of the shapes and the letters may add to the difference with an image of Chrome.
const MOST_MEAN: f32 = 1.0;
const MOST_WRONG: f32 = 0.01;

/// The mean difference of the channels of two images, in parts of 255, and the part of the pixels that differ in more
/// than a quarter of the scale.
fn far(a: &[u8], b: &[u8]) -> (f32, f32) {
    let many = |count: usize| f32::from(u16::try_from(count / 4).unwrap()) * 4.0;
    let count = many(a.len());
    let sum: f32 = a.iter().zip(b).map(|(a, b)| f32::from(a.abs_diff(*b))).sum();
    let wrong = a
        .as_chunks::<4>()
        .0
        .iter()
        .zip(b.as_chunks::<4>().0)
        .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 64));
    (sum / count, many(wrong.count()) / (count / 4.0))
}

#[test]
fn images_are_as_chrome_draws_them() {
    let folder = std::env::var_os("RT_OG_SCENES");
    let mut wrong = Vec::new();
    for scene in SCENES.split("# ").skip(1) {
        let (name, lines) = scene.split_once('\n').unwrap();
        let lines: Vec<Case<'_>> = lines.lines().map(read).collect();
        let Some(Node::Element(root)) = elements(&lines, 0).pop() else { panic!("{name}: the first line is a box") };
        let options = Options { width: 300, height: 200, fonts: &fonts() };
        let drawn = draw(&root, &options).unwrap();
        let file = format!("{}.png", name.replace(' ', "-"));
        if let Some(folder) = &folder {
            std::fs::write(Path::new(folder).join(&file), png::encode(&drawn)).unwrap();
        }
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/scenes").join(&file);
        let expected = png::decode(&std::fs::read(path).unwrap(), 60_000).unwrap();
        let (mean, part) = far(drawn.pixels(), expected.pixels());
        println!("{name}: {mean} {part}");
        if mean > MOST_MEAN || part > MOST_WRONG {
            wrong.push(format!("{name}: {mean} of mean, {part} of the pixels"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
