//! A site that is only files: the build makes every page of its routes, and the answers of its site files.
//! What a program would do at each request is refused.

use crate::codes;
use crate::entries::EntryKind;
use crate::graph::{Graph, GraphDiagnostic};
use crate::router::{File, GET, IMAGE, Router, Served, at_start, line};
use crate::still::{Asked, Still, asked, write_taken, wrong};

/// The name of the site file that may give several files.
const SITEMAP: &str = "sitemap";
/// What the router imports for them.
const PARTS: &str = "import { sitemapParts } from \"rt:http/site_files\";\n";

/// Makes the files of `served` ones of the build. Gives what of the site needs a server.
pub(crate) fn prepare(graph: &Graph, files: &mut [File], served: &[Served<'_>]) -> Vec<GraphDiagnostic> {
    let is_middleware = |id: &usize| graph.modules[*id].entry == Some(EntryKind::Middleware);
    let refused = |module, message: String| at_start(graph, module, codes::BUILD_STATIC, message);
    let of_middleware = graph.entries.iter().copied().filter(is_middleware);
    let mut found: Vec<GraphDiagnostic> =
        of_middleware.map(|module| refused(module, "a middleware runs at each request".to_owned())).collect();
    for route in served {
        let file = &mut files[route.file];
        if let Some(host) = route.host {
            let message = format!("the route is of the host `{host}`, and the files are those of one site");
            found.push(refused(file.module, message));
        }
        found.extend(asked_of_the_build(graph, file));
    }
    found.dedup();
    found
}

/// Asks the build for the page of `file`, whatever the page says. Gives what it has for each request.
fn asked_of_the_build(graph: &Graph, file: &mut File) -> Vec<GraphDiagnostic> {
    let refused = |export, message: &str| wrong(graph, export, codes::BUILD_STATIC, message);
    if let Some((_, export)) = file.methods.first().filter(|_| file.site == Some(IMAGE)) {
        return vec![refused(*export, "a server draws the social image, and a site of files has the PNG in `public/`")];
    }
    let is_made = |method: &str| method == GET && (file.page.is_some() || file.site.is_some());
    let others = file.methods.iter().filter(|(method, _)| !is_made(method));
    let mut found: Vec<GraphDiagnostic> =
        others.map(|(method, export)| refused(*export, &format!("`{method}` answers each request"))).collect();
    let Some(page) = &mut file.page else { return found };
    if let Some(export) = page.prerender.filter(|export| asked(graph, *export) == Some(Asked::Nothing)) {
        found.push(refused(export, "`prerender = false` asks for a page of each request"));
    }
    page.still = Some(page.still.map_or_else(|| Still::whole(page.component, page.paths), Still::without_holes));
    found
}

/// What the router imports for the site files of `files`.
pub(crate) fn head(files: &[File]) -> &'static str {
    if files.iter().any(|file| file.site == Some(SITEMAP)) { PARTS } else { "" }
}

/// Writes the functions with which the build makes the answer of the site file `at` for the route `route`. `more` goes
/// after the function of the file, as in its handler.
pub(crate) fn write(router: &mut Router, (at, file): (usize, &File), (route, pattern): (usize, &str), more: &str) {
    let Some((_, export)) = file.methods.first().filter(|_| file.site.is_some_and(|site| site != IMAGE)) else {
        return;
    };
    let (address, values) = if pattern.contains('*') {
        ("/:part", format!("() => sitemapParts(STILL_SITE, SITE${at}{more})"))
    } else {
        (pattern, "async () => [[]]".to_owned())
    };
    line(&mut router.text, format_args!("\nexport function start${route}(): Promise<void> {{"));
    let call = format!("start(STILL_SITE, {address:?}, null, {values}, (ctx) => GET${at}(ctx))");
    line(&mut router.text, format_args!("  return {call};\n}}"));
    write_taken(router, route, *export);
}
