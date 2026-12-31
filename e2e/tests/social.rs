//! The social images of a site: with titles in Latin, Arabic and Chinese letters, they are the ones that the whole fonts
//! draw, though the program only has the letters that it uses, and each one is soon drawn.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::{Toolchain, copy_folder, done, root};
use rt_image::png;
use rt_std_og::{Element, Font, Kind, Node, Options, draw};

const WIDTH: u32 = 1200;
const HEIGHT: u32 = 630;
const PIXELS: usize = 1200 * 630;
/// The fonts of the program, in the order in which a text asks them.
const FONTS: [(&str, &str); 3] = [
    ("latin.ttf", "rb_custom/PT_Sans-Caption-Web-Regular.ttf"),
    ("arabic.ttf", "text-rendering-tests/ArefRuqaa-Wasm.ttf"),
    ("chinese.otf", "rb_custom/NotoSansCJK.subset1.otf"),
];
/// The style of `opengraph-image.tsx`.
const STYLE: [(&str, &str); 5] = [
    ("background", "linear-gradient(135deg, #0b1120, #1e3a8a)"),
    ("color", "white"),
    ("padding", "48px"),
    ("font-size", "96px"),
    ("line-height", "1.3"),
];
/// The names and the titles of `titles.ts`.
const TITLES: [(&str, &str); 4] = [
    ("latin", "The quick fox, 2027"),
    ("arabic", "مرحبا بالعالم"),
    ("chinese", "你好你好"),
    ("all", "Hello مرحبا 你好"),
];
/// How many images say how long one takes.
const TIMED: usize = 9;
/// What an image may take on one core.
const MOST: Duration = Duration::from_millis(50);

/// The pixels of the image of `title` with the whole fonts `files`.
fn expected(title: &str, files: &[Vec<u8>]) -> Vec<u8> {
    let fonts = FONTS.into_iter().zip(files);
    let fonts: Vec<Font<'_>> =
        fonts.map(|((family, _), data)| Font { family, weight: 400, is_italic: false, data }).collect();
    let card = Element::new(Kind::Box, &STYLE, vec![Node::Text(title.to_owned())]);
    draw(&card, &Options { width: WIDTH, height: HEIGHT, fonts: &fonts }).expect("an image").pixels().to_vec()
}

fn images(client: &mut Client, files: &[Vec<u8>]) {
    for (name, title) in TITLES {
        let address = format!("/titles/{name}/opengraph-image.png");
        let page = client.get(&format!("/titles/{name}"));
        for tag in ["property=\"og:image\"", "name=\"twitter:image\""] {
            let tag = page.body.split("<meta ").find(|rest| rest.contains(tag)).unwrap_or_default();
            assert!(tag.contains(&address), "{name}: {tag:?} in {}", page.body);
        }
        let (answer, bytes) = client.get_bytes(&address);
        assert_eq!((answer.status, answer.header("content-type")), (200, Some("image/png")), "{name}: {answer:?}");
        assert_eq!(answer.header("cache-control"), Some("public, max-age=300"), "{name}");
        let drawn = png::decode(&bytes, PIXELS).expect("a PNG");
        let expected = expected(title, files);
        assert_eq!(drawn.pixels().len(), expected.len(), "{name}");
        let [own, whole] = [drawn.pixels(), &expected].map(|pixels| pixels.as_chunks::<4>().0);
        let wrong = own.iter().zip(whole).filter(|(own, whole)| own != whole).count();
        assert_eq!(wrong, 0, "{name}: so many pixels are not those of the whole fonts");
    }
}

/// Each name without a title of its own is another image, with that of `all`.
#[test]
fn an_image_is_soon_drawn() {
    let server = Server::start(&site().0, &[("RT_CORES", "1")]);
    let mut client = Client::connect(server.address);
    let mut times: Vec<Duration> = Vec::new();
    for image in 0..TIMED {
        let start = Instant::now();
        let (answer, _) = client.get_bytes(&format!("/titles/{image}/opengraph-image.png"));
        times.push(start.elapsed());
        assert_eq!(answer.status, 200, "{answer:?}");
    }
    times.sort_unstable();
    println!("images of {WIDTH}x{HEIGHT}: {times:?}");
    assert!(times[TIMED / 2] < MOST, "{times:?}");
}

/// Builds the site with its fonts, and gives its executable and them.
fn build() -> (PathBuf, [Vec<u8>; 3]) {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let toolchain = Toolchain::install(folder);
    let project = folder.join("social");
    let _ = fs::remove_dir_all(&project);
    copy_folder(&root().join("e2e/programs/social"), &project);
    let assets = project.join("assets");
    fs::create_dir_all(&assets).expect("the folder of the fonts");
    let files = FONTS.map(|(name, path)| {
        let font = fs::read(root().join("crates/rt-raster/tests/shape/fonts").join(path)).expect("a font");
        fs::write(assets.join(name), &font).expect("a font");
        font
    });
    done(toolchain.rt().arg("build").current_dir(&project));
    (project.join("dist/social"), files)
}

fn site() -> &'static (PathBuf, [Vec<u8>; 3]) {
    static SITE: OnceLock<(PathBuf, [Vec<u8>; 3])> = OnceLock::new();
    SITE.get_or_init(build)
}

#[test]
fn a_site_draws_the_titles_of_its_pages_in_three_scripts() {
    let (program, files) = site();
    let server = Server::start(program, &[("RT_CORES", "1")]);
    let mut client = Client::connect(server.address);
    images(&mut client, files);
    assert_eq!(server.stop().code, Some(0));
}
