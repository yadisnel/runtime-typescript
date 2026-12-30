//! Each drawing against the image that comes with it.

use std::fs;
use std::path::{Path, PathBuf};

use rt_raster::skia::{ColorU8, IntSize, Pixmap, Premultiplied, PremultipliedColorU8, Transform};
use rt_raster::svg::usvg::{ImageHrefResolver, Options, Resolvers, Tree};
use rt_raster::svg::{resvg, usvg};

const WIDTH: u32 = 300;
/// How far a channel may be from that of the image.
const CLOSE: u8 = 1;
const MOST_PIXELS: usize = 1 << 24;
/// How many drawings each folder has.
const FILTERS: usize = 411;
const MASKING: usize = 107;
const PAINT_SERVERS: usize = 171;
const PAINTING: usize = 305;
const SHAPES: usize = 133;
const STRUCTURE: usize = 258;

fn drawings() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/svg/drawings")
}

fn read(drawing: &Path) -> Tree {
    let options = Options { resources_dir: drawing.parent().map(Path::to_owned), ..Options::default() };
    let image_href = ImageHrefResolver {
        resolve_string: ImageHrefResolver::string_resolver(|path| fs::read(path).ok()),
        ..ImageHrefResolver::default()
    };
    let resolvers = Resolvers { image_href };
    Tree::from_data(&fs::read(drawing).unwrap(), &options, &resolvers).unwrap_or_else(|e| panic!("{drawing:?}: {e}"))
}

fn painted(tree: &Tree, size: IntSize, transform: Transform) -> Pixmap {
    let mut pixmap = Pixmap::new(size.width(), size.height()).unwrap();
    resvg::render(tree, transform, &mut pixmap.as_mut());
    pixmap
}

/// The drawings with a picture that the program of their images read with another decoder, and how many pixels are then
/// at `FARTHEST` from their image; no pixel is farther. With the pixels of that decoder in place of the picture, all of
/// them are the same.
///
/// The PNG has 16 bits: that program cuts the lower 8, and `rt-image` rounds. The others are a JPEG, which the program
/// reads with `zune-jpeg` 0.5.15, whose numbers do not round as those of `rt-jpeg`.
const OTHER_DECODER: [(&str, usize); 10] = [
    ("embedded-16bit-png", 76),
    ("embedded-jpeg-as-image-jpeg", 28),
    ("embedded-jpeg-as-image-jpg", 28),
    ("embedded-jpeg-without-mime", 28),
    ("external-jpeg", 28),
    ("float-size", 23),
    ("no-height", 22),
    ("no-width", 22),
    ("no-width-and-height", 28),
    ("width-and-height-set-to-auto", 28),
];
const FARTHEST: u8 = 2;

/// How many pixels of a drawing may be farther than `CLOSE` from those of its image.
fn known(drawing: &Path) -> usize {
    let is_of_picture = drawing.parent().is_some_and(|folder| folder.ends_with("structure/image"));
    let name = drawing.file_stem().and_then(|name| name.to_str()).unwrap();
    let known = OTHER_DECODER.iter().find(|(known, _)| is_of_picture && *known == name);
    known.map_or(0, |(_, pixels)| *pixels)
}

/// How many pixels of `actual` are not those of the image of the drawing, and how far the farthest one is.
fn differences(drawing: &Path, actual: &Pixmap) -> (usize, u8) {
    let file = fs::read(drawing.with_extension("png")).unwrap();
    let expected = rt_image::png::decode(&file, MOST_PIXELS).unwrap();
    assert_eq!((expected.width(), expected.height()), (actual.width(), actual.height()), "{drawing:?}");
    let pixels = expected.pixels().as_chunks::<4>().0;
    let far = actual.pixels().iter().zip(pixels).map(|(actual, expected)| distance(*actual, *expected));
    far.filter(|far| *far > CLOSE).fold((0, 0), |(count, most), far| (count + 1, most.max(far)))
}

/// The image has its colours without their alpha, so those of `actual` lose what a file loses.
fn distance(actual: PremultipliedColorU8, [red, green, blue, alpha]: [u8; 4]) -> u8 {
    let channels = |color: PremultipliedColorU8| [color.red(), color.green(), color.blue(), color.alpha()];
    let expected = ColorU8::from_rgba(red, green, blue, alpha).premultiply();
    let actual = actual.demultiply().premultiply();
    channels(actual).iter().zip(channels(expected)).map(|(a, b)| a.abs_diff(b)).max().unwrap_or(0)
}

fn files_in(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files_in(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "svg") {
            found.push(path);
        }
    }
}

/// Paints the drawings of `group` at the width of their images.
fn check(group: &str, count: usize) {
    let mut files = Vec::new();
    files_in(&drawings().join("tests").join(group), &mut files);
    files.sort();
    assert_eq!(files.len(), count);
    let wrong: Vec<_> = files
        .iter()
        .filter_map(|file| {
            let tree = read(file);
            let size = tree.size().to_int_size().scale_to_width(WIDTH).unwrap();
            let (width, height) = (tree.size().width(), tree.size().height());
            let transform = Transform::from_scale(size.width() as f32 / width, size.height() as f32 / height);
            let (pixels, most) = differences(file, &painted(&tree, size, transform));
            let is_wrong = pixels > known(file) || most > FARTHEST;
            is_wrong.then(|| format!("{}: {pixels} pixels, the farthest by {most}", file.display()))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn check_extra(name: &str, scale: f32) {
    let file = drawings().join("extra").join(name).with_extension("svg");
    let tree = read(&file);
    let size = tree.size().to_int_size().scale_by(scale).unwrap();
    assert_eq!(differences(&file, &painted(&tree, size, Transform::from_scale(scale, scale))).0, 0, "{name}");
}

fn check_node(name: &str, id: &str) {
    let file = drawings().join("extra").join(name).with_extension("svg");
    let tree = read(&file);
    let node: &usvg::Node = tree.node_by_id(id).unwrap();
    let size = node.abs_layer_bounding_box().unwrap().size().to_int_size();
    let mut pixmap = Pixmap::new(size.width(), size.height()).unwrap();
    resvg::render_node(node, Transform::identity(), &mut pixmap.as_mut()).unwrap();
    assert_eq!(differences(&file, &pixmap).0, 0, "{name}");
}

#[test]
fn filters() {
    check("filters", FILTERS);
}

#[test]
fn masking() {
    check("masking", MASKING);
}

#[test]
fn paint_servers() {
    check("paint-servers", PAINT_SERVERS);
}

#[test]
fn painting() {
    check("painting", PAINTING);
}

#[test]
fn shapes() {
    check("shapes", SHAPES);
}

#[test]
fn structure() {
    check("structure", STRUCTURE);
}

#[test]
fn drawings_at_their_own_size() {
    let names = [
        "group-with-only-transform",
        "subpixel-rect-position",
        "transformed-rect",
        "hidden-element",
        "simple-stroke",
        "fill-and-stroke",
        "paint-order=stroke",
        "stroke-linecap=square",
        "miter-join-with-acute-angle",
        "horizontal-line",
        "horizontal-line-no-stroke",
        "translate-outside-viewbox",
    ];
    for name in names {
        check_extra(name, 1.0);
    }
    check_extra("filter-region-precision", 10.0);
}

#[test]
fn a_node_alone() {
    check_node("filter-on-empty-group", "g1");
    check_node("filter-with-transform-on-shape", "g1");
}

#[test]
fn a_drawing_reads_no_file_that_its_caller_does_not_allow() {
    let drawing = "<svg xmlns='http://www.w3.org/2000/svg' width='1' height='1'><image href='/etc/hosts.svg'/></svg>";
    let tree = Tree::from_str(drawing, &Options::default(), &Resolvers::default()).unwrap();
    assert!(!tree.root().has_children());
}
