//! Drawings of anybody inside an image, which ask for more pixels than the image has.

use std::fmt::Write as _;

use rt_image::{Image, png};
use rt_std_og::{Element, Error, Kind, Options, draw};

const SIDE: u32 = 100;

/// The image of a page with a drawing whose elements are `body`.
fn drawn(body: &str) -> Result<Image, Error> {
    let file = format!("<svg xmlns='http://www.w3.org/2000/svg' width='100' height='100'>{body}</svg>");
    let picture = Element::new(Kind::Image(file.into_bytes()), &[("width", "100px"), ("height", "100px")], Vec::new());
    draw(&picture, &Options { width: SIDE, height: SIDE, fonts: &[] })
}

#[test]
fn layers_as_large_as_the_image() {
    let layer = "<g opacity='.5'><rect width='100' height='100'/></g>";
    assert!(drawn(&layer.repeat(100)).is_ok());
    assert!(drawn(&layer.repeat(2500)).is_err());
}

#[test]
fn the_tile_of_a_pattern_is_larger_than_the_image() {
    let tile = |side: u32| {
        drawn(&format!(
            "<pattern id='p' patternUnits='userSpaceOnUse' width='{side}' height='{side}'><rect width='9' height='9'/>\
             </pattern><rect width='100' height='100' fill='url(#p)'/>"
        ))
    };
    assert!(tile(1000).is_ok());
    assert!(tile(9000).is_err());
}

#[test]
fn a_filter_with_a_large_matrix() {
    let filtered = |order: usize| {
        let matrix = "1 ".repeat(order * order);
        drawn(&format!(
            "<filter id='f'><feConvolveMatrix order='{order}' kernelMatrix='{matrix}'/></filter>\
             <rect width='100' height='100' filter='url(#f)'/>"
        ))
    };
    assert!(filtered(3).is_ok());
    assert!(filtered(100).is_err());
}

#[test]
fn a_line_of_dashes_that_are_not_seen() {
    let dashed = |count: usize| {
        let line = "<path d='M 0 5 H 100' stroke='red' stroke-dasharray='.0002'/>";
        drawn(&line.repeat(count))
    };
    assert!(dashed(1).is_ok());
    assert!(dashed(5).is_err());
}

#[test]
fn a_wide_line_of_tiny_dashes() {
    let line = "<path d='M 6 40 L 90 60' stroke='red' stroke-width='60' stroke-dasharray='.002 0'/>";
    assert!(drawn(&line.repeat(3)).is_err());
    assert!(drawn(&line.replace(".002 0", "2 1").repeat(3)).is_ok());
}

#[test]
fn a_curve_that_is_very_enlarged() {
    let curve = "<path transform='scale(1e30 1)' stroke='red' fill='none' d='M 0 0 C 9 1 -9 2 9 9'/>";
    assert!(drawn(curve).is_ok());
    assert!(drawn(&curve.repeat(100)).is_err());
    assert!(drawn(&curve.replace("1e30", "1").repeat(100)).is_ok());
}

#[test]
fn a_line_that_goes_far_away() {
    let line = "<path d='M 100 52 L 90 -1e27' stroke='red' stroke-width='17' stroke-linecap='round'/>";
    assert!(drawn(line).is_ok());
}

#[test]
fn many_lines_through_all_the_rows() {
    let lines = |count: usize| drawn(&format!("<path d='M 0 0{}'/>", " L 9 100 L 90 0".repeat(count)));
    assert!(lines(1000).is_ok());
    assert!(lines(100_000).is_err());
}

#[test]
fn a_small_file_of_many_pixels_in_many_places() {
    let file = png::encode(&Image::new(2000, 2000, vec![255; 16_000_000]).unwrap());
    let mut address = String::new();
    for byte in &file {
        write!(address, "%{byte:02x}").unwrap();
    }
    let picture = format!("<image width='100' height='100' href='data:image/png,{address}'/>");
    assert!(drawn(&picture).is_ok());
    assert!(drawn(&picture.repeat(10)).is_err());
}

#[test]
fn elements_one_inside_another() {
    let nested =
        |depth: usize| drawn(&format!("{}<rect width='9' height='9'/>{}", "<g>".repeat(depth), "</g>".repeat(depth)));
    assert!(nested(100).is_ok());
    assert!(nested(200).is_err());
}

/// A drawing that is read is also painted over the stack of a thread.
#[test]
fn a_drawing_almost_as_deep_as_it_may_be() {
    let shape = "<rect width='9' height='9'/>";
    let layer = "<g opacity='.9' transform='translate(1)'>";
    let deep = format!("{}{shape}{}", layer.repeat(120), "</g>".repeat(120));
    assert!(drawn(&deep).is_ok());
    let mask = |at: usize| format!("<mask id='m{at}'><g mask='url(#m{})'>{shape}</g></mask>", at + 1);
    let masks: String = (0..40).map(mask).collect();
    assert!(drawn(&format!("{masks}<g mask='url(#m0)'>{shape}</g>")).is_ok());
}
