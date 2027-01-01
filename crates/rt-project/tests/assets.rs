//! The assets that a project imports: the types of their modules, what is wrong with them and the files of a build.

use std::fs;
use std::path::{Path, PathBuf};

use rt_font::Font;
use rt_project::analysis::{Analysis, analyse, analyse_with};
use rt_project::assets::Making;
use rt_project::disk::Disk;
use rt_project::pool::{Threads, deep};
use rt_project::project::Project;
use rtc_assets::image::Kept;
use rtc_diag::Code;
use rtc_types::Library;

const MANIFEST: &str = "[package]\nname = \"a\"\nversion = \"1.0.0\"\n";

/// No build came before.
struct Nothing;

impl Kept for Nothing {
    fn read(&self, _: &str) -> Option<Vec<u8>> {
        None
    }

    fn write(&self, _: &str, _: &[u8]) {}
}

fn vector(path: &str) -> Vec<u8> {
    fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(path)).expect("a file of the tests")
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str, files: &[(&str, &[u8])]) -> Self {
        let path = std::env::temp_dir().join(format!("rt-assets-{name}-{}", std::process::id()));
        for (file, bytes) in files {
            let file = path.join(file);
            fs::create_dir_all(file.parent().expect("a folder")).expect("the folder");
            fs::write(file, bytes).expect("the file");
        }
        Self(path.canonicalize().expect("the folder"))
    }

    fn project(&self) -> Project {
        let path = self.0.join("rt.toml");
        let text = fs::read_to_string(&path).unwrap_or_else(|_| MANIFEST.to_owned());
        Project::of(&path, &text).expect("a project")
    }

    fn checked(&self) -> Analysis {
        deep(|| analyse(&self.project(), &[], Threads(2), &Disk).expect("the modules"))
    }

    fn built(&self) -> Analysis {
        self.built_for(None)
    }

    fn built_for(&self, cdn: Option<&str>) -> Analysis {
        self.built_as(Making::Files { kept: &Nothing, cdn, is_static: false, is_release: false })
    }

    fn built_as(&self, making: Making<'_>) -> Analysis {
        deep(|| analyse_with(&self.project(), &[], (Threads(2), making), &Disk).expect("the modules"))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Each diagnostic as `code file [text]: message`.
fn told(analysis: &Analysis) -> Vec<String> {
    let one = |found: &rtc_diag::Diagnostic| {
        let span = &found.primary.as_ref().expect("a place").span;
        let source = &analysis.sources[span.file];
        let text = &source.text[span.start as usize..span.end as usize];
        format!("{} {} [{text}]: {}", found.code, source.path, found.message)
    };
    analysis.found.iter().map(one).collect()
}

/// The text of the module `path`.
fn module<'a>(analysis: &'a Analysis, path: &str) -> &'a str {
    &analysis.sources.iter().find(|source| source.path == path).expect("the module").text
}

fn names(analysis: &Analysis) -> Vec<&str> {
    let mut names: Vec<&str> = analysis.assets.outputs.iter().map(|output| output.name.as_str()).collect();
    names.sort_unstable();
    names
}

#[test]
fn each_import_has_its_type() {
    let main = "import logo from \"./logo.png\";\nimport styles from \"./card.module.css\";\nimport \"./global.css\";\n\
        import inter from \"./font.ttf\";\nimport robots from \"./robots.txt\";\n\
        import data from \"./data.json\" with { type: \"json\" };\n\
        const width: i32 = logo.width;\nconst blur: string | null = logo.blur;\n\
        const widest: i32 = logo.sources.reduce((most, one) => one.width > most ? one.width : most, 0 as i32);\n\
        const texts: string[] = [logo.url, logo.type, styles.card, styles[\"big-one\"], inter.family, inter.url,\n  \
        robots.url, robots.type, data.name];\nconst ages: number[] = data.ages;\n\
        console.log(width, blur, widest, texts, ages);\n";
    let folder = Folder::new(
        "types",
        &[
            ("src/main.ts", main.as_bytes()),
            ("src/logo.png", &vector("rt-image/tests/vectors/source-180x100.png")),
            ("src/card.module.css", b".card, .big-one { top: 0 }"),
            ("src/global.css", b"body { margin: 0 }"),
            ("src/font.ttf", &vector("rt-font/tests/fonts/positions.ttf")),
            ("src/robots.txt", b"User-agent: *"),
            ("src/data.json", b"{\"name\": \"a\", \"ages\": [1, 2.5]}"),
        ],
    );
    assert_eq!(told(&folder.checked()), [""; 0]);
    let built = folder.built();
    assert_eq!(told(&built), [""; 0]);
    assert!(module(&built, "src/logo.png").contains("width: 180,\n  height: 100,\n  blur: \"data:image/webp;base64,"));
    let ends: Vec<_> = names(&built).iter().map(|name| name.split('.').next().unwrap_or_default()).collect();
    assert_eq!(ends, ["card", "font", "global", "logo", "robots"]);
}

#[test]
fn a_file_that_asset_names_is_served_as_it_is() {
    let main = "import { asset } from \"rt:ui\";\nimport logo from \"../assets/logo.png\";\n\
        import data from \"../assets/a.json\" with { type: \"json\" };\n\
        const all: { url: string; type: string }[] = [asset(\"a.json\"), asset(\"logo.png\"), asset(\"css/a.css\")];\n\
        console.log(logo.width, data.b, all.length);\n";
    let folder = Folder::new(
        "named",
        &[
            ("src/main.ts", main.as_bytes()),
            ("assets/logo.png", &vector("rt-image/tests/vectors/source-180x100.png")),
            ("assets/a.json", b"{ \"b\": 1 }"),
            ("assets/css/a.css", b"a { }"),
            ("assets/unused.txt", b""),
        ],
    );
    let built = folder.built();
    // These tests have no toolchain, whose module only gives the name.
    assert!(told(&built).iter().all(|one| one.starts_with(Code::ModuleUnknownStd.name())), "{:?}", told(&built));
    let ends: Vec<_> = names(&built).iter().map(|name| name.split('.').next().unwrap_or_default()).collect();
    assert_eq!(ends, ["a", "a", "logo"]);
    let sheet = built.assets.outputs.iter().find(|one| one.media_type.starts_with("text/css")).expect("the sheet");
    assert_eq!(sheet.plain, b"a { }");
    assert!(built.assets.sheets.is_empty());
    assert!(module(&built, "assets/./a.json").contains("type: \"application/json"));
}

#[test]
fn a_type_of_an_asset_is_checked() {
    let main = "import logo from \"./logo.svg\";\nimport data from \"./data.json\" with { type: \"json\" };\n\
        export const wrong: string = logo.width;\nexport const other: string = data.age;\n";
    let folder = Folder::new(
        "wrong-types",
        &[("src/main.ts", main.as_bytes()), ("src/logo.svg", b"<svg/>"), ("src/data.json", b"{\"age\": 3}")],
    );
    let found = told(&folder.checked());
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found.iter().all(|one| one.contains("src/main.ts")), "{found:?}");
}

#[test]
fn a_page_gets_the_widths_that_its_components_ask_for() {
    let page = "import { Image as Picture } from \"rt:ui\";\nimport logo from \"./logo.png\";\n\
        import photo from \"./photo.png\";\nimport { Card } from \"./card.tsx\";\n\
        export const page = () => <div><Picture src={logo} sizes=\"30px\" alt=\"a\" />\
        <Picture src={photo} alt=\"b\" /><Card src={photo} /></div>;\n";
    let card = "import { Image } from \"rt:ui\";\nexport const Card = (props: { src: unknown }) => \
        <Image src={props.src} widths={[20, 5000]} alt=\"\" />;\n";
    let image = vector("rt-image/tests/vectors/source-180x100.png");
    let folder = Folder::new(
        "widths",
        &[
            ("src/routes/index.tsx", page.as_bytes()),
            ("src/routes/card.tsx", card.as_bytes()),
            ("src/routes/logo.png", &image),
            ("src/routes/photo.png", &vector("rt-image/tests/vectors/source-45x35.png")),
        ],
    );
    let built = folder.built();
    let files = built.assets.images(&Nothing, Threads(3)).expect("the images");
    let stems: Vec<_> = files.iter().map(|file| file.name.split('.').next().unwrap_or_default()).collect();
    // 20 and 5000 are of the component whose image is a value, so they go to both. 60 is twice 30.
    let logo = ["logo-20", "logo-30", "logo-60", "logo-180"];
    let photo = ["photo-20", "photo-23", "photo-45"];
    assert_eq!(stems, [&logo[..], &logo, &photo, &photo].concat());
    for file in &files {
        let text = [module(&built, "src/routes/logo.png"), module(&built, "src/routes/photo.png")].concat();
        assert!(text.contains(&format!("\"/_a/{}\"", file.name)), "{} is not in {text}", file.name);
    }
}

/// The widths of the smaller files of a photograph of 180 by 100 in the program with these modules.
fn widths_with(name: &str, modules: &[(&str, &str)]) -> Vec<String> {
    let image = vector("rt-image/tests/vectors/source-180x100.png");
    let modules = modules.iter().map(|(path, text)| (*path, text.as_bytes()));
    let files: Vec<(&str, &[u8])> = modules.chain([("src/routes/photo.png", &*image)]).collect();
    let built = Folder::new(name, &files).built();
    let made = built.assets.images(&Nothing, Threads(3)).expect("the images");
    let width = |file: &rtc_assets::output::Output| {
        Some(file.name.strip_suffix(".webp")?.split('.').next()?.strip_prefix("photo-")?.to_owned())
    };
    made.iter().filter_map(width).collect()
}

#[test]
fn an_image_without_sizes_has_the_widths_of_its_sides() {
    let cases: [(&str, &[&str]); 8] = [
        ("", &["90", "180"]),
        ("width={40}", &["40", "80"]),
        ("width=\"40\" height={9}", &["40", "80"]),
        // As wide as its shape makes it.
        ("height={20}", &["36", "72"]),
        ("width={40} sizes=\"30px\"", &["30", "60"]),
        // It may be as wide as any screen, and none of its files is wider than the photograph.
        ("width=\"50%\"", &["180"]),
        ("width={rest.wide}", &["180"]),
        ("{...rest.others}", &["180"]),
    ];
    for (place, (attributes, wanted)) in cases.into_iter().enumerate() {
        let page = format!(
            "import {{ Image }} from \"rt:ui\";\nimport photo from \"./photo.png\";\n\
             export const page = (rest: {{ wide: i32; others: {{ height?: i32 }} }}) => \
             <Image src={{photo}} alt=\"\" {attributes} />;\n"
        );
        assert_eq!(widths_with(&format!("sides-{place}"), &[("src/routes/index.tsx", &page)]), wanted, "{attributes}");
    }
}

#[test]
fn an_image_component_with_another_name_gives_smaller_files_too() {
    let import = "import photo from \"./photo.png\";\n";
    let whole = format!(
        "import * as ui from \"rt:ui\";\n{import}export const page = () => <ui.Image src={{photo}} alt=\"\" width={{40}} />;\n"
    );
    assert_eq!(widths_with("library", &[("src/routes/index.tsx", &whole)]), ["40", "80"]);
    let page = format!(
        "import {{ Picture }} from \"./picture.ts\";\n{import}\
         export const page = () => <Picture src={{photo}} alt=\"\" />;\n"
    );
    let others = [
        "export { Image as Picture } from \"rt:ui\";\n",
        "import { Image } from \"rt:ui\";\nexport { Image as Picture };\n",
        "import { Image } from \"rt:ui\";\nexport const Picture = Image;\n",
    ];
    for (place, other) in others.into_iter().enumerate() {
        let files = [("src/routes/index.tsx", &*page), ("src/routes/picture.ts", other)];
        assert_eq!(widths_with(&format!("other-name-{place}"), &files), ["180"], "{other}");
    }
}

#[test]
fn a_cdn_goes_before_every_address() {
    let folder = Folder::new(
        "cdn",
        &[
            ("src/main.ts", b"import \"./a.css\";\nimport text from \"./b.txt\";\nconsole.log(text.url);\n"),
            ("src/a.css", b"a { background: url(b.txt) }"),
            ("src/b.txt", b"b"),
        ],
    );
    let built = folder.built_for(Some("https://cdn.example.com/x/"));
    let text = &built.assets.outputs.iter().find(|output| output.name.starts_with("b.")).expect("the text").name;
    let address = format!("https://cdn.example.com/x/_a/{text}");
    assert!(module(&built, "src/b.txt").contains(&address), "{}", module(&built, "src/b.txt"));
    let sheets: Vec<&str> = built.assets.sheets.values().map(|sheet| sheet.text.as_str()).collect();
    assert_eq!(sheets, [format!("a{{background:url({address})}}")]);
}

#[test]
fn the_path_of_the_application_goes_before_every_address() {
    let manifest = format!("{MANIFEST}[routing]\nbase_path = \"/app\"\n");
    let main = "import text from \"./b.txt\";\nconsole.log(text.url);\n";
    let files: [(&str, &[u8]); 3] =
        [("rt.toml", manifest.as_bytes()), ("src/main.ts", main.as_bytes()), ("src/b.txt", b"b")];
    let folder = Folder::new("base", &files);
    let own = folder.built();
    assert!(module(&own, "src/b.txt").contains("\"/app/_a/b."), "{}", module(&own, "src/b.txt"));
    let of_cdn = folder.built_for(Some("https://cdn.test"));
    assert!(module(&of_cdn, "src/b.txt").contains("\"https://cdn.test/_a/b."), "{}", module(&of_cdn, "src/b.txt"));
}

#[test]
fn the_classes_of_two_sheets_have_different_names() {
    let main = "import a from \"./a.module.css\";\nimport b from \"./b.module.css\";\nconsole.log(a.x, b.x);\n";
    let sheet = b".x { top: 0 }";
    let files: [(&str, &[u8]); 3] =
        [("src/main.ts", main.as_bytes()), ("src/a.module.css", sheet), ("src/b.module.css", sheet)];
    let folder = Folder::new("scopes", &files);
    let (first, second) = (folder.built(), folder.built());
    assert_ne!(module(&first, "src/a.module.css"), module(&first, "src/b.module.css"));
    assert_eq!(module(&first, "src/a.module.css"), module(&second, "src/a.module.css"));
}

#[test]
fn the_font_keeps_the_characters_of_the_program_and_of_the_manifest() {
    let left = |manifest: &str, text: &str| {
        let main = format!("import font from \"./font.ttf\";\nconsole.log(font.url, \"{text}\");\n");
        let boxes = vector("rt-font/tests/fonts/boxes.ttf");
        let name = format!("font-{}-{}", manifest.len(), text.len());
        let files: [(&str, &[u8]); 3] =
            [("rt.toml", manifest.as_bytes()), ("src/main.ts", main.as_bytes()), ("src/font.ttf", &boxes)];
        let built = Folder::new(&name, &files).built();
        let font = Font::read(&built.assets.outputs[0].plain).expect("a font");
        "afiáz☀😀".chars().filter(|character| font.has(*character)).collect::<String>()
    };
    let none = format!("{MANIFEST}[build.fonts]\nkeep = []\n");
    let some = format!("{MANIFEST}[build.fonts]\nkeep = [\"U+0061-0066\", \"U+2600\"]\n");
    assert_eq!(left(&none, "Á"), "á");
    assert_eq!(left(&some, "z"), "afz☀");
    assert_eq!(left(MANIFEST, ""), "afiz");
}

#[test]
fn the_font_keeps_the_characters_that_the_sheets_show() {
    let main = "import font from \"./font.ttf\";\nimport \"./a.css\";\nconsole.log(font.url);\n";
    let boxes = vector("rt-font/tests/fonts/boxes.ttf");
    let files: [(&str, &[u8]); 4] = [
        ("src/main.ts", main.as_bytes()),
        ("src/a.css", b"@import \"./b.css\";\na::before { content: \"\\2600\" }\n"),
        ("src/b.css", "a::after { content: \"😀\" }\n".as_bytes()),
        ("src/font.ttf", &boxes),
    ];
    let built = Folder::new("font-of-sheets", &files).built();
    let font = built.assets.outputs.iter().find(|output| output.media_type == "font/woff2").expect("a font");
    let font = Font::read(&font.plain).expect("a font");
    assert!("☀😀".chars().all(|character| font.has(character)));
}

#[test]
fn a_problem_is_at_its_place() {
    let main = "import styles from \"./a.module.css\";\nimport other from \"./b.module.css\";\n\
        import image from \"./a.png\";\nimport font from \"./a.woff2\";\nimport \"./c.css\";\n\
        console.log(styles.titel, styles[\"no\"], styles.title, other.any, image.url, font.url);\n";
    let folder = Folder::new(
        "problems",
        &[
            ("src/main.ts", main.as_bytes()),
            ("src/a.module.css", b".title { top: 0 }"),
            ("src/b.module.css", b".b { top 0 }"),
            ("src/c.css", b"@import './d.css'; a { b: url(no.png) }"),
            ("src/d.css", b"@import '//x.test/y.css';"),
            ("src/a.png", b"no image"),
            ("src/a.woff2", b"no font"),
        ],
    );
    let mut found = told(&folder.checked());
    found.sort();
    let font = found.iter().position(|one| one.contains("a.woff2")).expect("the font");
    let font = found.remove(font);
    assert!(font.starts_with(&format!("{} src/main.ts [\"./a.woff2\"]: `a.woff2` cannot", Code::AssetFont.name())));
    assert_eq!(
        found,
        [
            "asset::css src/b.module.css [top]: This is neither a declaration nor a rule",
            "asset::css-class src/main.ts [\"no\"]: `a.module.css` has no class `no`",
            "asset::css-class src/main.ts [titel]: `a.module.css` has no class `titel`",
            "asset::image src/main.ts [\"./a.png\"]: `a.png` cannot be in a page: it is not a PNG, JPEG, WebP, GIF, \
             AVIF or SVG image",
            "asset::remote-import src/d.css ['//x.test/y.css']: `//x.test/y.css` is in another site; copy the sheet \
             into the project",
        ]
    );
}

#[test]
fn a_sheet_that_names_no_file_says_which() {
    let folder = Folder::new(
        "missing",
        &[("src/main.ts", b"import \"./c.css\";\nconsole.log(1);\n"), ("src/c.css", b"a { b: url(no.png) }")],
    );
    let expected = "module::not-found src/c.css [url(no.png)]: There is no file `src/no.png`";
    assert_eq!(told(&folder.checked()), [expected]);
}

#[test]
fn rt_dev_serves_the_files_as_they_are() {
    let main = "import logo from \"./logo.png\";\nimport inter from \"./font.ttf\";\nimport \"./global.css\";\n\
        import styles from \"./card.module.css\";\n\
        console.log(logo.url, logo.sources.length, inter.url, styles.card);\n";
    let (logo, font) =
        (vector("rt-image/tests/vectors/source-180x100.png"), vector("rt-font/tests/fonts/positions.ttf"));
    let files: [(&str, &[u8]); 5] = [
        ("src/main.ts", main.as_bytes()),
        ("src/logo.png", &logo),
        ("src/font.ttf", &font),
        ("src/global.css", b"body { margin: 0 }"),
        ("src/card.module.css", b".card { top: 0 }"),
    ];
    let folder = Folder::new("whole", &files);
    let built = folder.built_as(Making::Whole { kept: &Nothing, library: &Library::default() });
    assert_eq!(told(&built), [""; 0]);
    let of = |name: &str| built.assets.outputs.iter().find(|output| output.name.starts_with(name)).expect("a file");
    assert_eq!((&of("logo.").plain, &of("font.").plain), (&logo, &font));
    assert!(
        of("font.").name.rsplit('.').next() == Some("ttf")
            && module(&built, "src/font.ttf").contains(&of("font.").name)
    );
    assert!(built.assets.outputs.iter().all(|output| output.gzip.is_none() && output.brotli.is_none()));
    assert!(module(&built, "src/logo.png").contains("sources: []"), "{}", module(&built, "src/logo.png"));
    let made = built.assets.images(&Nothing, Threads(1)).expect("no image to make");
    assert_eq!(made.len(), 0);
    // Whoever changes the style sheets knows where they are, and the names of the classes.
    let styles: Vec<_> = built.assets.styles.iter().collect();
    let [(card, of_card), (global, of_global)] = styles[..] else { panic!("{styles:?}") };
    assert!(card.ends_with(" src/card.module.css") && global.ends_with(" src/global.css"), "{styles:?}");
    assert_eq!(of_global.address, format!("/_a/{}", of("global.").name));
    assert!(of_card.module.contains("card") && of_card.address.starts_with("/_a/card.module."), "{of_card:?}");
}
