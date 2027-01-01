//! Drawings of some kilobytes that ask for a work without end.

use std::cell::Cell;
use std::fmt::Write as _;

use rt_raster::svg::simplecss::{AttributeOperator, Element, PseudoClass, Selector};
use rt_raster::svg::usvg::{Error, Options, Resolvers, Tree};

/// The levels of a drawing where each one refers twice to the next.
const LEVELS: usize = 11;

fn drawing(body: &str) -> String {
    format!(
        "<svg xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink' width='9' height='9'>{body}</svg>"
    )
}

fn read(body: &str) -> Result<Tree, Error> {
    Tree::from_str(&drawing(body), &Options::default(), &Resolvers::default())
}

/// A shape with few points and a long list of them, so a conversion costs much and has little memory.
fn long_shape(attributes: &str) -> String {
    format!("<path d='M 0 0 h 1 v 1{}' {attributes}/>", " ".repeat(16_000))
}

/// The elements that `level` writes from the name of one and that of the next, and a shape that uses the first.
fn doubled(level: impl Fn(usize) -> String, use_of_first: &str) -> String {
    let levels: String = (0..LEVELS).map(level).collect();
    format!("<defs>{levels}</defs><rect width='9' height='9' {use_of_first}/>")
}

#[test]
fn masks_that_use_others_twice() {
    let level = |at: usize| {
        let used = if at + 1 == LEVELS { String::new() } else { format!("mask='url(#m{})'", at + 1) };
        format!("<mask id='m{at}'>{0}{0}</mask>", long_shape(&used))
    };
    assert!(read(&doubled(level, "mask='url(#m0)'")).is_err());
}

#[test]
fn clip_paths_that_use_others_twice() {
    let level = |at: usize| {
        let used = if at + 1 == LEVELS { String::new() } else { format!("clip-path='url(#c{})'", at + 1) };
        format!("<clipPath id='c{at}' clipPathUnits='objectBoundingBox'>{0}{0}</clipPath>", long_shape(&used))
    };
    assert!(read(&doubled(level, "clip-path='url(#c0)'")).is_err());
}

#[test]
fn patterns_that_use_others_twice() {
    let level = |at: usize| {
        let used = if at + 1 == LEVELS { String::new() } else { format!("fill='url(#p{})'", at + 1) };
        format!("<pattern id='p{at}' width='1' height='1'>{0}{0}</pattern>", long_shape(&used))
    };
    assert!(read(&doubled(level, "fill='url(#p0)'")).is_err());
}

#[test]
fn a_marker_in_each_vertex_of_a_long_line() {
    let marker = format!("<marker id='a' markerWidth='1' markerHeight='1'>{}</marker>", long_shape(""));
    let line = format!("<path marker-mid='url(#a)' d='M 0 0{}'/>", " h 1".repeat(1100));
    assert!(read(&format!("{marker}{line}")).is_err());
}

#[test]
fn an_element_that_is_used_once_in_each_place_is_read() {
    let level = |at: usize| {
        let used = if at + 1 == LEVELS { String::new() } else { format!("mask='url(#m{})'", at + 1) };
        format!("<mask id='m{at}'>{}</mask>", long_shape(&used))
    };
    assert!(read(&doubled(level, "mask='url(#m0)'")).unwrap().root().has_children());
}

#[test]
fn a_chain_of_masks_counts_as_elements_one_inside_another() {
    let mut masks = String::new();
    for at in 0..20 {
        write!(masks, "<mask id='m{at}'><rect width='9' height='9' mask='url(#m{})'/></mask>", at + 1).unwrap();
    }
    let text = drawing(&format!("{masks}<mask id='m20'><rect width='9' height='9'/></mask><g mask='url(#m0)'/>"));
    let with_depth = |max_depth| {
        let options = Options { max_depth, ..Options::default() };
        Tree::from_str(&text, &options, &Resolvers::default())
    };
    assert!(with_depth(60).is_ok());
    assert!(with_depth(30).is_err());
}

/// A drawing inside the attribute of another.
fn inside(file: &[u8]) -> String {
    let address = rt_encoding_core::base64(file);
    format!("<image width='9' height='9' href='data:image/svg+xml;base64,{address}'/>")
}

fn packed(text: &str) -> Vec<u8> {
    rt_deflate::gzip::compress(text.as_bytes(), 1)
}

#[test]
fn compressed_drawings_inside_another_have_a_text_between_all() {
    let large = |length: usize| drawing(&format!("<rect width='9' height='9'/>{}", " ".repeat(length)));
    let one = inside(&packed(&large(6 << 20)));
    assert!(read(&one).unwrap().root().has_children());
    assert!(read(&one.repeat(3)).is_err());
    assert!(Tree::from_data(&packed(&large(17 << 20)), &Options::default(), &Resolvers::default()).is_err());
}

/// How many drawings `tree` has one inside another.
fn levels(group: &rt_raster::svg::usvg::Group) -> usize {
    let below = group.children().iter().map(|node| match node {
        rt_raster::svg::usvg::Node::Group(group) => levels(group),
        rt_raster::svg::usvg::Node::Image(image) => match image.kind() {
            rt_raster::svg::usvg::ImageKind::SVG(tree) => 1 + levels(tree.root()),
            _ => 0,
        },
        _ => 0,
    });
    below.max().unwrap_or(0)
}

#[test]
fn drawings_inside_others_have_an_end() {
    let mut text = drawing("<rect width='9' height='9'/>");
    for _ in 0..8 {
        text = drawing(&inside(text.as_bytes()));
    }
    let tree = Tree::from_str(&text, &Options::default(), &Resolvers::default()).unwrap();
    assert_eq!(levels(tree.root()), 4);
}

#[test]
fn a_style_sheet_costs_for_each_element() {
    let sheet = format!("<style>.a {{ fill: red{} }}</style>", " ".repeat(2 << 20));
    assert!(read(&format!("{sheet}<rect width='9' height='9'/>")).is_ok());
    assert!(read(&format!("{sheet}{}", "<rect width='9' height='9'/>".repeat(1000))).is_err());
}

#[test]
fn a_text_costs_each_time_that_it_is_used() {
    let text = format!("<text id='t'>{}</text>", "a".repeat(400_000));
    assert!(read(&format!("{text}{}", "<use xlink:href='#t'/>".repeat(60))).is_err());
}

#[test]
fn an_entity_costs_each_time_that_it_is_referenced() {
    let with_uses = |count: usize| {
        let entity = "a".repeat(200_000);
        let uses = "&e;".repeat(count);
        format!("<!DOCTYPE svg [<!ENTITY e '{entity}'>]>{}", drawing(&format!("<g id='{uses}'/><title>{uses}</title>")))
    };
    let read = |text: &str| Tree::from_str(text, &Options::default(), &Resolvers::default());
    assert!(read(&with_uses(2)).is_ok());
    assert!(read(&with_uses(50)).is_err());
}

#[test]
fn a_long_chain_of_gradients_ends_before_its_stops() {
    let chain = |length: usize| {
        let mut links = String::new();
        for at in 1..length {
            write!(links, "<linearGradient id='l{at}' xlink:href='#l{}'/>", at - 1).unwrap();
        }
        let stops =
            "<linearGradient id='l0'><stop stop-color='red'/><stop offset='1' stop-color='blue'/></linearGradient>";
        read(&format!("{stops}{links}<rect width='9' height='9' fill='url(#l{})'/>", length - 1)).unwrap()
    };
    assert_eq!(chain(10).linear_gradients().len(), 1);
    assert_eq!(chain(100).linear_gradients().len(), 0);
}

/// A text of `length` letters, each one with its position.
fn placed_letters(family: &str, length: usize) -> String {
    let places = "1 ".repeat(length);
    format!("<text font-family=\"{family}\" x=\"{places}\">{}</text>", "a".repeat(length))
}

#[test]
fn a_position_in_each_letter_of_a_text_with_many_fonts() {
    assert!(read(&placed_letters(&["b"; 8000].join(","), 400)).is_err());
    assert!(read(&placed_letters("b, serif", 4000)).is_ok());
}

#[test]
fn many_texts_along_one_long_line() {
    let line = "<path id=\"p\" d=\"M 0 0 h 1 v 1".to_owned() + &" ".repeat(16_000) + "\"/>";
    let with_texts = |count: usize| {
        let texts = "<textPath xlink:href=\"#p\">a</textPath>".repeat(count);
        read(&format!("<defs>{line}</defs><text>{texts}</text>"))
    };
    assert!(with_texts(10).is_ok());
    assert!(with_texts(1100).is_err());
}

/// The elements of a chain, which counts how many times they are looked at.
struct Link<'a> {
    depth: usize,
    looks: &'a Cell<usize>,
}

impl Element for Link<'_> {
    fn parent_element(&self) -> Option<Self> {
        self.depth.checked_sub(1).map(|depth| Self { depth, looks: self.looks })
    }

    fn prev_sibling_element(&self) -> Option<Self> {
        None
    }

    fn has_local_name(&self, name: &str) -> bool {
        self.looks.set(self.looks.get() + 1);
        name == if self.depth == 0 { "svg" } else { "g" }
    }

    fn attribute_matches(&self, _: &str, _: AttributeOperator<'_>) -> bool {
        false
    }

    fn pseudo_class_matches(&self, _: PseudoClass<'_>) -> bool {
        false
    }
}

#[test]
fn a_selector_with_many_ancestors_looks_at_each_one_a_few_times() {
    let looks = Cell::new(0);
    let element = Link { depth: 24, looks: &looks };
    let is_found = |text: &str| Selector::parse(text).unwrap().matches(&element);
    assert!(is_found("svg g g g > g g g"));
    assert!(!is_found("svg > svg g g"));
    looks.set(0);
    assert!(!is_found("x g g g g g g g"));
    assert!(looks.get() < 100, "{}", looks.get());
}

#[test]
fn the_box_of_a_very_wide_line_comes_from_its_points() {
    let line = |width: &str| {
        let tree = read(&format!("<path d='M 1 1 C 2 3 4 5 6 7' fill='none' stroke='red' stroke-width='{width}'/>"));
        tree.unwrap().root().children()[0].stroke_bounding_box().unwrap()
    };
    // Half of the width, four times: the most that a corner goes out.
    assert_eq!(line("1000000").left(), 1.0 - 2_000_000.0);
    assert!(line("2").left() > -1.0);
}
