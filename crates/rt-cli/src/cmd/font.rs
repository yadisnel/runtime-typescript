//! `rt font add`: a font of Google Fonts in the folder of the project, with its license.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::{fs, io};

use rt_http_proto::http1::Request;
use rt_pkg::http::Client;

use crate::args::{Invocation, UsageError};
use crate::cmd::check::without_project;
use crate::cmd::project;
use crate::commands::{Output, exit};

/// The folder of the fonts of a project.
const FOLDER: &str = "assets/fonts";
const LICENSE: &str = "LICENSE.txt";
/// The repository of Google Fonts, which has the license of each family.
const REPOSITORY: &str = "https://raw.githubusercontent.com/google/fonts/main";
/// The licenses that are taken: the folder of the repository, the file with its text, and its name there.
const LICENSES: [(&str, &str, &str); 2] = [("ofl", "OFL.txt", "OFL"), ("apache", "LICENSE.txt", "APACHE2")];
/// What gives the rules of a family.
const RULES: &str = "https://fonts.googleapis.com/css2";
/// Where the files of the fonts are.
const FILES: &str = "https://fonts.gstatic.com/";
/// The service gives WOFF2 files, apart for each subset, only to a program that says it is a browser that reads them.
const AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";
/// The longest answer. A file of a subset with the characters of a language of Asia has some megabytes.
const MAX: usize = 32 << 20;
const OK: u16 = 200;
/// The weights that a font may have.
const WEIGHTS: std::ops::RangeInclusive<u16> = 1..=1000;

/// What gives the bytes of an address; nothing when there is nothing there.
type Fetch<'a> = dyn FnMut(&str) -> Result<Option<Vec<u8>>, String> + 'a;

/// What is asked for.
#[derive(Clone, Debug)]
struct Wanted {
    family: String,
    weights: Vec<u16>,
    subsets: Vec<String>,
}

/// A rule of a family: a weight of a subset and the file that has it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Face {
    subset: String,
    weight: String,
    file: String,
}

/// Why there is no font.
#[derive(Debug, PartialEq, Eq)]
enum Refusal {
    /// The font cannot be had: its name, its license, a weight or a subset.
    Family(String),
    /// The service gives no answer, or one that is not right.
    Service(String),
}

/// Downloads a font.
pub fn run(invocation: &Invocation) -> Output {
    let usage = |message: String| Output::usage(&UsageError { message, command: Some(invocation.command.name) });
    let wanted = match wanted(invocation) {
        Ok(wanted) => wanted,
        Err(message) => return usage(message),
    };
    let project = match project(invocation) {
        Ok(project) => project,
        Err(error) => return without_project(invocation, error),
    };
    let folder = Path::new(FOLDER).join(named(&wanted.family, "-"));
    let note = |text: String| if invocation.has("--quiet") { Output::default() } else { Output::note(text) };
    if project.folder.join(&folder).exists() {
        return note(format!("`{}` is there already: remove it to download the font again\n", folder.display()));
    }
    if invocation.offline() {
        return Output::error("a font is downloaded, and the command runs without a network", exit::ENVIRONMENT);
    }
    let found = Client::new().map_err(Refusal::Service).and_then(|mut client| {
        let mut fetch = |address: &str| get(&mut client, address);
        files(&wanted, &mut fetch)
    });
    let files = match found {
        Ok(files) => files,
        Err(Refusal::Family(message)) => return Output::error(&message, exit::FAILURE),
        Err(Refusal::Service(message)) => return Output::error(&message, exit::ENVIRONMENT),
    };
    match written(&project.folder.join(&folder), &files) {
        Ok(()) => note(format!("`{}` has the font `{}`: {}\n", folder.display(), wanted.family, names(&files))),
        Err((path, error)) => Output::error(&format!("cannot write `{}`: {error}", path.display()), exit::ENVIRONMENT),
    }
}

fn names(files: &BTreeMap<String, Vec<u8>>) -> String {
    files.keys().map(|name| format!("`{name}`")).collect::<Vec<_>>().join(", ")
}

fn wanted(invocation: &Invocation) -> Result<Wanted, String> {
    let [action, family] = invocation.arguments.as_slice() else {
        return Err("`rt font` does one thing: `rt font add <family>`".to_owned());
    };
    if action != "add" {
        return Err(format!("`rt font` has no action `{action}`: use `rt font add <family>`"));
    }
    let is_family = family.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ');
    if !is_family || family.trim().is_empty() {
        return Err(format!("`{family}` is not the name of a family, which has letters, digits and spaces"));
    }
    let list = |name: &str, default: &str| -> Vec<String> {
        let given = invocation.value(name).unwrap_or(default);
        given.split(',').map(|one| one.trim().to_owned()).collect()
    };
    let weight = |text: String| {
        let weight = text.parse().ok().filter(|weight| WEIGHTS.contains(weight));
        weight.ok_or_else(|| format!("`{text}` is not a weight: one goes from 1 to 1000"))
    };
    let mut weights = list("--weights", "400").into_iter().map(weight).collect::<Result<Vec<u16>, String>>()?;
    weights.sort_unstable();
    weights.dedup();
    let subsets = list("--subsets", "latin");
    let is_subset = |name: &String| !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if let Some(wrong) = subsets.iter().find(|name| !is_subset(name)) {
        return Err(format!("`{wrong}` is not the name of a subset"));
    }
    Ok(Wanted { family: family.trim().to_owned(), weights, subsets })
}

/// The name of a family in small letters, with something between its words.
fn named(family: &str, between: &str) -> String {
    family.split_whitespace().map(str::to_lowercase).collect::<Vec<_>>().join(between)
}

fn get(client: &mut Client, address: &str) -> Result<Option<Vec<u8>>, String> {
    let request = Request { headers: vec![("User-Agent".to_owned(), AGENT.to_owned())], ..Request::new("GET", "/") };
    let answer = client.send(address, &request, MAX)?;
    match answer.status {
        OK => Ok(Some(answer.body)),
        400 | 404 => Ok(None),
        status => Err(format!("`{address}` answers with the status {status}")),
    }
}

fn text(bytes: Vec<u8>, address: &str) -> Result<String, Refusal> {
    String::from_utf8(bytes).map_err(|_| Refusal::Service(format!("`{address}` does not answer with text")))
}

/// The value of a field of the first level of the description of a family.
fn field<'t>(description: &'t str, name: &str) -> Option<&'t str> {
    let of = |line: &'t str| line.strip_prefix(name)?.strip_prefix(": \"")?.strip_suffix('"');
    description.lines().find_map(of)
}

/// The text of the license of a family, if it is one of those that are taken.
fn license(family: &str, fetch: &mut Fetch<'_>) -> Result<Vec<u8>, Refusal> {
    for (folder, file, name) in LICENSES {
        let base = format!("{REPOSITORY}/{folder}/{}", named(family, ""));
        let address = format!("{base}/METADATA.pb");
        let Some(found) = fetch(&address).map_err(Refusal::Service)? else { continue };
        let description = text(found, &address)?;
        // Two families may have the same letters with other spaces.
        let own = field(&description, "name").unwrap_or_default();
        if !own.eq_ignore_ascii_case(family) {
            return Err(Refusal::Family(format!("there is no font `{family}` in Google Fonts; there is `{own}`")));
        }
        if field(&description, "license") != Some(name) {
            break;
        }
        let license = fetch(&format!("{base}/{file}")).map_err(Refusal::Service)?;
        return license.ok_or_else(|| Refusal::Service(format!("`{base}` has no license")));
    }
    let why = "with the license OFL or Apache-2.0, which are the ones that rt takes";
    Err(Refusal::Family(format!("Google Fonts has no font `{family}` {why}")))
}

/// The rules of a style sheet of the service, where a comment has the subset of the rule that it goes before.
fn faces(sheet: &str) -> Vec<Face> {
    let value = |rule: &str, name: &str| {
        let line = rule.lines().find_map(|line| line.trim().strip_prefix(name)?.strip_prefix(':'))?;
        Some(line.trim().trim_end_matches(';').to_owned())
    };
    let face = |part: &str| {
        let (subset, rule) = part.split_once("*/")?;
        let source = value(rule, "src")?;
        let file = source.strip_prefix("url(")?.split_once(')')?.0.trim_matches(['"', '\'']).to_owned();
        Some(Face { subset: subset.trim().to_owned(), weight: value(rule, "font-weight")?, file })
    };
    sheet.split("/*").skip(1).filter_map(face).collect()
}

/// The files of a font by their names, its license among them.
fn files(wanted: &Wanted, fetch: &mut Fetch<'_>) -> Result<BTreeMap<String, Vec<u8>>, Refusal> {
    let license = license(&wanted.family, fetch)?;
    let weights: Vec<String> = wanted.weights.iter().map(ToString::to_string).collect();
    let family = wanted.family.split_whitespace().collect::<Vec<_>>().join("+");
    let address = format!("{RULES}?family={family}:wght@{}", weights.join(";"));
    let sheet = fetch(&address).map_err(Refusal::Service)?;
    let shown = || format!("`{}` has not every weight of {}", wanted.family, weights.join(", "));
    let faces = faces(&text(sheet.ok_or_else(|| Refusal::Family(shown()))?, &address)?);
    let mut out = BTreeMap::from([(LICENSE.to_owned(), license)]);
    for subset in &wanted.subsets {
        let own: Vec<&Face> = faces.iter().filter(|face| face.subset == *subset).collect();
        if own.is_empty() {
            let mut known: Vec<&str> = faces.iter().map(|face| face.subset.as_str()).collect();
            known.sort_unstable();
            known.dedup();
            let message = format!("`{}` has no subset `{subset}`; it has {}", wanted.family, known.join(", "));
            return Err(Refusal::Family(message));
        }
        // A variable font gives the same file for each weight.
        let mut by_file: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for face in own {
            by_file.entry(&face.file).or_default().push(&face.weight);
        }
        for (file, weights) in by_file {
            if !file.starts_with(FILES) {
                return Err(Refusal::Service(format!("`{file}` is not a file of Google Fonts")));
            }
            let bytes = fetch(file).map_err(Refusal::Service)?;
            let bytes = bytes.ok_or_else(|| Refusal::Service(format!("`{file}` is not there")))?;
            let name = format!("{}-{}-{subset}.woff2", named(&wanted.family, "-"), weights.join("-"));
            out.insert(name, bytes);
        }
    }
    Ok(out)
}

/// Writes the files in a new folder, which is not there when one fails.
fn written(folder: &Path, files: &BTreeMap<String, Vec<u8>>) -> Result<(), (PathBuf, io::Error)> {
    fs::create_dir_all(folder).map_err(|error| (folder.to_owned(), error))?;
    for (name, bytes) in files {
        let path = folder.join(name);
        if let Err(error) = fs::write(&path, bytes) {
            // The folder is new: what it has is of this command.
            let _ = fs::remove_dir_all(folder);
            return Err((path, error));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;

    use super::{Refusal, Wanted, files, named, written};

    const DESCRIPTION: &str = "name: \"Open Sans\"\nlicense: \"OFL\"\nfonts {\n  name: \"Open Sans\"\n}\n";
    const SHEET: &str = "/* greek */\n@font-face {\n  font-weight: 400;\n  src: url(https://fonts.gstatic.com/s/g.woff2) format('woff2');\n}\n\
        /* latin */\n@font-face {\n  font-weight: 400;\n  src: url(https://fonts.gstatic.com/s/l.woff2) format('woff2');\n}\n\
        /* latin */\n@font-face {\n  font-weight: 700;\n  src: url(https://fonts.gstatic.com/s/l.woff2) format('woff2');\n}\n";

    fn wanted(subsets: &[&str]) -> Wanted {
        let subsets = subsets.iter().map(|name| (*name).to_owned()).collect();
        Wanted { family: "Open Sans".to_owned(), weights: vec![400, 700], subsets }
    }

    /// The names of the files, or why there are none, with a service that has these answers by the end of the address.
    fn found(wanted: &Wanted, answers: &[(&str, &str)]) -> (Result<Vec<String>, Refusal>, Vec<String>) {
        let mut asked = Vec::new();
        let mut fetch = |address: &str| {
            asked.push(address.to_owned());
            let answer = answers.iter().find(|(end, _)| address.ends_with(end));
            Ok(answer.map(|(_, text)| text.as_bytes().to_vec()))
        };
        let files = files(wanted, &mut fetch).map(|files| files.into_keys().collect());
        (files, asked)
    }

    const SERVICE: [(&str, &str); 5] = [
        ("ofl/opensans/METADATA.pb", DESCRIPTION),
        ("ofl/opensans/OFL.txt", "the license"),
        ("css2?family=Open+Sans:wght@400;700", SHEET),
        ("l.woff2", "latin"),
        ("g.woff2", "greek"),
    ];

    #[test]
    fn a_font_comes_with_its_license_and_a_file_for_each_subset() {
        let (files, _) = found(&wanted(&["latin", "greek"]), &SERVICE);
        assert_eq!(
            files.expect("the files"),
            ["LICENSE.txt", "open-sans-400-700-latin.woff2", "open-sans-400-greek.woff2"]
        );
        assert_eq!(named("Open Sans", "-"), "open-sans");
    }

    #[test]
    fn the_license_is_next_to_the_font() {
        let place = std::env::temp_dir().join(format!("rt-font-{}", std::process::id()));
        let files = [("LICENSE.txt", "the license"), ("open-sans-400-latin.woff2", "latin")];
        let files: BTreeMap<_, _> = files.map(|(name, text)| (name.to_owned(), text.as_bytes().to_vec())).into();
        written(&place.join("open-sans"), &files).expect("the files");
        for (name, bytes) in &files {
            assert_eq!(&fs::read(place.join("open-sans").join(name)).expect("a file"), bytes);
        }
        // A folder that has a part of the files would say that the font is there.
        let wrong = BTreeMap::from([("a".to_owned(), Vec::new()), ("no/folder".to_owned(), Vec::new())]);
        let (path, _) = written(&place.join("other"), &wrong).expect_err("no folder");
        assert_eq!((path, place.join("other").exists()), (place.join("other/no/folder"), false));
        fs::remove_dir_all(&place).expect("the folder of the test");
    }

    #[test]
    fn a_font_with_another_license_is_not_downloaded() {
        let other = DESCRIPTION.replace("OFL", "UFL");
        let answers = [("ofl/opensans/METADATA.pb", other.as_str()), SERVICE[2], SERVICE[3]];
        let (files, asked) = found(&wanted(&["latin"]), &answers);
        assert!(matches!(files, Err(Refusal::Family(why)) if why.contains("OFL or Apache-2.0")));
        assert_eq!(asked.len(), 1, "{asked:?}");
        let (files, asked) = found(&wanted(&["latin"]), &[]);
        assert!(matches!(files, Err(Refusal::Family(_))));
        assert_eq!(asked.len(), 2, "{asked:?}");
    }

    #[test]
    fn what_the_font_has_not_is_told() {
        let (files, _) = found(&wanted(&["thai"]), &SERVICE);
        let why = "`Open Sans` has no subset `thai`; it has greek, latin".to_owned();
        assert_eq!(files, Err(Refusal::Family(why)));
        let (files, _) = found(&wanted(&["latin"]), &SERVICE[..2]);
        assert_eq!(files, Err(Refusal::Family("`Open Sans` has not every weight of 400, 700".to_owned())));
    }

    #[test]
    fn a_file_of_another_place_is_refused() {
        let sheet = SHEET.replace("fonts.gstatic.com", "fonts.example");
        let answers = [SERVICE[0], SERVICE[1], (SERVICE[2].0, sheet.as_str()), SERVICE[3]];
        let (files, _) = found(&wanted(&["latin"]), &answers);
        assert!(matches!(files, Err(Refusal::Service(_))));
    }
}
