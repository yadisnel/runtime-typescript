//! The assets that a program imports: the module that each import gives, and the files that the program serves.

pub(crate) mod classes;
mod styles;
mod uses;
mod written;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use rt_toml::tree::Value;
use rtc_assets::css::{Fault, bundled, parse, print, scoped, shown, texts};
use rtc_assets::font::{Characters, Face, face, font};
use rtc_assets::image::{ImageError, Kept, picture, size};
use rtc_assets::manifest::address;
use rtc_assets::module::{ImageFacts, Kind, SHEET, classes, file, font as font_module, kind};
use rtc_assets::output::Output;
use rtc_diag::{Code, Diagnostic, Source, Span};
use rtc_resolve::assets::is_named;
use rtc_resolve::graph::{Graph, GraphModule};
use rtc_resolve::provider::SourceProvider;
use rtc_resolve::rules::{Context, TargetKind, root_folder};
use rtc_syntax::json::json_module_source;
use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::Library;

use crate::hot::Islands;
use crate::manifest::Manifest;
use crate::pool::Threads;
use crate::schema::character_range;
use styles::Styles;
use uses::Uses;

/// How much of the assets a command needs.
#[derive(Clone, Copy)]
pub enum Making<'k> {
    /// The types of their modules, and what is wrong with them.
    Types,
    /// The files too.
    Files {
        /// The images of other builds.
        kept: &'k dyn Kept,
        /// The address that the files are served from, when it is not the one of the program.
        cdn: Option<&'k str>,
        /// Whether they are those of a site without a program, whose pages the build makes.
        is_static: bool,
        /// Whether the build is of the release mode.
        is_release: bool,
    },
    /// The files as they are in the project, for `rt dev`: no smaller forms, no other sizes and whole fonts.
    Whole {
        /// The images of other builds.
        kept: &'k dyn Kept,
        /// What the builds before left of the check of the standard library.
        library: &'k Library,
    },
}

impl<'k> Making<'k> {
    /// What the builds before left of the check of the standard library.
    pub(crate) const fn library(self) -> Option<&'k Library> {
        match self {
            Self::Whole { library, .. } => Some(library),
            Self::Types | Self::Files { .. } => None,
        }
    }
}

/// A style sheet of a program, for whoever changes it while the program runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Style {
    /// Where it is served.
    pub address: String,
    /// The module that its import gives, which has the names of its classes.
    pub module: String,
}

/// The file of a style sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetFile {
    /// Its rules.
    pub text: String,
    /// Where it is served.
    pub address: String,
    /// The name in the pages of each class of a CSS module, by the one that the sheet has.
    pub classes: BTreeMap<String, String>,
}

/// The files that a program serves.
#[derive(Debug, Default)]
pub struct Assets {
    /// Those that are made.
    pub outputs: Vec<Output>,
    /// The images whose smaller files are still to be made.
    images: Vec<Waiting>,
    /// The style sheets, by the module of each one in the graph.
    pub sheets: BTreeMap<usize, SheetFile>,
    /// Where each font is served, by its module in the graph.
    pub fonts: BTreeMap<usize, String>,
    /// The style sheets, by the package and the path of each one.
    pub styles: BTreeMap<String, Style>,
    /// The islands, in a build of `rt dev`.
    pub islands: Islands,
}

/// An image, by its name, and the widths that the pages ask for.
#[derive(Debug)]
struct Waiting {
    name: String,
    bytes: Vec<u8>,
    widths: Vec<u32>,
}

impl Assets {
    /// The style sheets of the pages of `graph`; none for a command that makes no file.
    pub(crate) fn styles_of<'s>(&'s self, graph: &'s Graph, making: Making<'_>) -> Option<Styles<'s>> {
        let is_whole = match making {
            Making::Types => return None,
            Making::Files { .. } => false,
            Making::Whole { .. } => true,
        };
        Some(Styles::new(graph, self, is_whole))
    }

    /// Makes the smaller files of the images, on as many threads as `threads` says.
    ///
    /// # Errors
    ///
    /// The name of the image that cannot be made and why.
    pub fn images(&self, kept: &dyn Kept, threads: Threads) -> Result<Vec<Output>, (String, ImageError)> {
        let of_image = |image: &'_ Waiting| {
            let named = |error| (image.name.clone(), error);
            let picture = picture(&image.name, &image.bytes, &image.widths, kept).map_err(named)?;
            let made = threads.each(picture.variants.iter().collect(), |variant| picture.output(variant, kept));
            made.into_iter().collect::<Result<Vec<Output>, _>>().map_err(named)
        };
        self.images.iter().map(of_image).collect::<Result<Vec<_>, _>>().map(|files| files.concat())
    }
}

/// What the modules of a graph that are not TypeScript give.
pub(crate) struct Loaded {
    pub assets: Assets,
    /// The modules of the sheets that are wrong.
    pub broken: Vec<usize>,
    pub found: Vec<Diagnostic>,
}

/// Gives each JSON and asset module of `graph` its tree, and `sources` the text of it. A style sheet with problems goes
/// after the sources as it is in the project, since they point into it.
pub(crate) fn load(
    graph: &mut Graph,
    sources: &mut Vec<Source>,
    manifest: &Manifest,
    (context, files): (&Context, &(dyn SourceProvider + Sync)),
    (making, threads): (Making<'_>, Threads),
) -> Loaded {
    let is_of_assets = |kind| graph.modules.iter().any(|module| module.kind == kind);
    if !is_of_assets(TargetKind::Asset) && !is_of_assets(TargetKind::Json) {
        return Loaded { assets: Assets::default(), broken: Vec::new(), found: Vec::new() };
    }
    let characters = matches!(making, Making::Files { .. }).then(|| {
        let keep = manifest.get("build.fonts.keep").map(|keep| {
            let items = if let Value::Array(items) = keep { items.as_slice() } else { &[] };
            let ranges = items.iter().filter_map(|item| match &item.value {
                Value::String(text) => character_range(text),
                _ => None,
            });
            ranges.collect::<Vec<_>>()
        });
        let texts = [uses::texts(graph), of_sheets(graph, context, files)];
        Characters::of(texts.iter().map(String::as_str), keep.as_deref())
    });
    // The program serves its assets under its own path, and a CDN has no part in it.
    let base = if let Making::Files { cdn: Some(cdn), .. } = making { cdn } else { manifest.text("routing.base_path") };
    let loader = Loader { files, context, uses: Uses::of(graph), characters, base, making };
    let modules: Vec<(usize, &GraphModule)> =
        graph.modules.iter().enumerate().filter(|(_, module)| module.kind == TargetKind::Asset).collect();
    let each = threads.each(modules, |(id, module)| (id, loader.asset(id, module)));
    let mut ready = Loaded { assets: Assets::default(), broken: Vec::new(), found: Vec::new() };
    for (id, one) in each {
        let is_broken = one.found.iter().any(|wrong| wrong.at.is_some());
        ready.broken.extend(is_broken.then_some(id));
        ready.found.extend(one.found.into_iter().map(|wrong| wrong.placed(id, graph, sources)));
        ready.assets.outputs.extend(one.outputs);
        ready.assets.images.extend(one.image);
        ready.assets.fonts.extend(one.font.map(|address| (id, address)));
        if let Some(sheet) = one.sheet {
            let style = Style { address: sheet.file.address.clone(), module: one.text.clone() };
            ready.assets.styles.insert(sheet.path, style);
            ready.assets.sheets.insert(id, sheet.file);
        }
        set(graph, sources, id, one.text);
    }
    // A file that is imported and named by `asset` too is one file.
    let mut known = BTreeSet::new();
    ready.assets.outputs.retain(|output| known.insert(output.name.clone()));
    for id in 0..graph.modules.len() {
        let module = &graph.modules[id];
        if module.kind == TargetKind::Json && module.program.is_some() {
            let text = json_module_source(&module.source).unwrap_or_default();
            set(graph, sources, id, text);
        }
    }
    ready
}

/// The texts that the style sheets of `graph` show. One that is wrong is told when it is made.
fn of_sheets(graph: &Graph, context: &Context, files: &(dyn SourceProvider + Sync)) -> String {
    let is_sheet = |module: &&GraphModule| {
        module.kind == TargetKind::Asset && matches!(kind(&module.path), Kind::Classes | Kind::Sheet)
    };
    let of_module = |module: &GraphModule| {
        let folder = root_folder(context, &module.root).unwrap_or_default();
        let all = texts(&module.path, &|path| files.read(&format!("{folder}/{path}"))).unwrap_or_default();
        all.values().filter_map(|text| parse(text).ok().map(|sheet| shown(&sheet))).collect::<String>()
    };
    graph.modules.iter().filter(is_sheet).map(of_module).collect()
}

/// Makes `text` the module `id`.
fn set(graph: &mut Graph, sources: &mut [Source], id: usize, text: String) {
    graph.modules[id].program = parse_file(text.as_bytes(), FileKind::Ts).program;
    sources[id].text = text;
}

/// What an asset gives.
#[derive(Default)]
struct Made {
    /// The text of its module.
    text: String,
    outputs: Vec<Output>,
    image: Option<Waiting>,
    sheet: Option<Sheet>,
    /// Where a font is served.
    font: Option<String>,
    found: Vec<Wrong>,
}

/// A style sheet, by its package and its path.
struct Sheet {
    path: String,
    file: SheetFile,
}

/// A problem of an asset.
struct Wrong {
    code: Code,
    message: String,
    /// The path and the text of the file, and the bytes in it; without them the import is what is marked.
    at: Option<(String, String, usize, usize)>,
}

impl Wrong {
    fn of_import(code: Code, message: String) -> Vec<Self> {
        vec![Self { code, message, at: None }]
    }

    /// The diagnostic, in the file with the problem, which `sources` gets, or in the first import of the module `id`.
    fn placed(self, id: usize, graph: &Graph, sources: &mut Vec<Source>) -> Diagnostic {
        let found = self.code.diagnostic(self.message);
        if let Some((path, text, start, end)) = self.at {
            let origin = sources[id].origin.clone();
            let known =
                sources.iter().skip(graph.modules.len()).position(|one| one.path == path && one.origin == origin);
            let file = known.map_or(sources.len(), |place| place + graph.modules.len());
            if file == sources.len() {
                sources.push(Source { path, text, origin });
            }
            let number = |place: usize| u32::try_from(place).unwrap_or(u32::MAX);
            return found.at(Span { file, start: number(start), end: number(end) }, "");
        }
        let mut edges = graph.modules.iter().enumerate().flat_map(|(from, module)| {
            module.imports.iter().filter(|edge| edge.target == Some(id)).map(move |edge| (from, edge))
        });
        match edges.next() {
            Some((from, edge)) => found.at(Span { file: from, start: edge.start, end: edge.end }, ""),
            None => found,
        }
    }
}

struct Loader<'a> {
    files: &'a (dyn SourceProvider + Sync),
    context: &'a Context,
    uses: Uses,
    /// Those of the fonts, when the files are made.
    characters: Option<Characters>,
    base: &'a str,
    making: Making<'a>,
}

impl Loader<'_> {
    fn asset(&self, id: usize, module: &GraphModule) -> Made {
        let name = module.path.rsplit('/').next().unwrap_or(&module.path);
        let kind = if is_named(&module.path) { Kind::File } else { kind(&module.path) };
        match kind {
            Kind::Image => self.image(id, name, &module.source),
            Kind::Font => self.font(name, &module.source),
            kind @ (Kind::Classes | Kind::Sheet) => self.sheet(kind, name, module),
            Kind::File => {
                let output = self.output(name, module.source.clone());
                let text = file(&self.address(&output.name), output.media_type);
                Made { text, outputs: vec![output], ..Made::default() }
            }
        }
    }

    /// The file `name` that the program serves.
    fn output(&self, name: &str, bytes: Vec<u8>) -> Output {
        if let Making::Whole { .. } = self.making { Output::whole(name, bytes) } else { Output::new(name, bytes) }
    }

    fn address(&self, name: &str) -> String {
        address(name, self.base)
    }

    fn image(&self, id: usize, name: &str, bytes: &[u8]) -> Made {
        let mut made = Made::default();
        let facts = size(bytes).and_then(|(width, height)| {
            let (kept, widths) = match self.making {
                Making::Types => return Ok(ImageFacts { width, height, ..ImageFacts::default() }),
                Making::Files { kept, .. } => (kept, self.uses.widths(id, (width, height))),
                Making::Whole { kept, .. } => (kept, Vec::new()),
            };
            let picture = picture(name, bytes, &widths, kept)?;
            let facts = ImageFacts::of(&picture, |name| self.address(name));
            made.image = (!picture.variants.is_empty()).then(|| Waiting {
                name: name.to_owned(),
                bytes: bytes.to_vec(),
                widths,
            });
            made.outputs.push(picture.original);
            Ok(facts)
        });
        made.text = facts.as_ref().map_or_else(|_| ImageFacts::default().module(), ImageFacts::module);
        made.found = facts.err().map_or_else(Vec::new, |error| {
            Wrong::of_import(Code::AssetImage, format!("`{name}` cannot be in a page: {error}"))
        });
        made
    }

    fn font(&self, name: &str, bytes: &[u8]) -> Made {
        let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
        let made = match (&self.characters, self.making) {
            (_, Making::Whole { .. }) => face(bytes).map(|face| (face, Some(self.output(name, bytes.to_vec())))),
            (None, _) => face(bytes).map(|face| (face, None)),
            (Some(characters), _) => {
                font(bytes, characters).map(|made| (made.face, Some(Output::new(&format!("{stem}.woff2"), made.bytes))))
            }
        };
        match made {
            Ok((face, output)) => {
                let url = output.as_ref().map(|output| self.address(&output.name));
                let text = font_module(&face, stem, url.as_deref().unwrap_or_default());
                Made { text, outputs: output.into_iter().collect(), font: url, ..Made::default() }
            }
            Err(error) => {
                let none = Face { family: None, weight: "400".to_owned(), style: "normal" };
                let found = Wrong::of_import(Code::AssetFont, format!("`{name}` cannot be used as a font: {error}"));
                Made { text: font_module(&none, stem, ""), found, ..Made::default() }
            }
        }
    }

    fn sheet(&self, kind: Kind, name: &str, module: &GraphModule) -> Made {
        let folder = root_folder(self.context, &module.root).unwrap_or_default();
        let read = |path: &str| self.files.read(&format!("{folder}/{path}"));
        let outputs = RefCell::new(Vec::new());
        let served = |path: &str| {
            let output = self.output(path.rsplit('/').next().unwrap_or(path), read(path)?);
            let address = self.address(&output.name);
            outputs.borrow_mut().push(output);
            Some(address)
        };
        let all = match texts(&module.path, &read) {
            Ok(all) => all,
            Err(found) => return wrong_sheet(kind, found, &read),
        };
        let sheet = match bundled(&module.path, &all, &served) {
            Ok(sheet) => sheet,
            Err(found) => return wrong_sheet(kind, found, &read),
        };
        let path = format!("{:?} {}", module.root, module.path);
        let (sheet, names, module) = if kind == Kind::Classes {
            // The same file has the same names in every build.
            let digits = rt_blake3::hash(path.as_bytes());
            let suffix = digits[..3].iter().fold(String::new(), |text, byte| format!("{text}{byte:02x}"));
            let own = scoped(sheet, &suffix);
            let module = classes(&own.classes);
            (own.sheet, own.classes, module)
        } else {
            (sheet, BTreeMap::new(), SHEET.to_owned())
        };
        let text = print(&sheet);
        let output = self.output(name, text.clone().into_bytes());
        let sheet = Sheet { path, file: SheetFile { text, address: self.address(&output.name), classes: names } };
        let outputs = outputs.into_inner().into_iter().chain([output]).collect();
        Made { text: module, outputs, sheet: Some(sheet), ..Made::default() }
    }
}

/// The module of a sheet that is wrong. What a program reads of it is no error, since its classes are not known.
fn wrong_sheet(kind: Kind, found: Vec<rtc_assets::css::Wrong>, read: &dyn Fn(&str) -> Option<Vec<u8>>) -> Made {
    let placed = |wrong: rtc_assets::css::Wrong| {
        let text = crate::analysis::readable(&read(&wrong.file).unwrap_or_default());
        let code = match wrong.fault {
            Fault::Css => Code::AssetCss,
            Fault::Remote => Code::AssetRemoteImport,
            Fault::Missing => Code::ModuleNotFound,
        };
        let (start, end) = (wrong.problem.start, wrong.problem.end);
        Wrong { code, message: wrong.problem.message, at: Some((wrong.file, text, start, end)) }
    };
    let text = if kind == Kind::Classes { classes(&BTreeMap::new()) } else { SHEET.to_owned() };
    Made { text, found: found.into_iter().map(placed).collect(), ..Made::default() }
}
