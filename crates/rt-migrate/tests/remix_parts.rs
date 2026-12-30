//! What each construct of Remix becomes, and why some are left (070 FR-002).

use rt_migrate::{File, Migrated, remix::migrate};

/// A file with imports of all the names that the bodies of the tests use.
const IMPORTS: &str = "import { createCookie, data as answer, json, redirect } from \"@remix-run/node\";\nimport { Form, Link, Links, \
    Meta, NavLink, Outlet, Scripts, useActionData, useFetcher, useLoaderData, useLocation, useNavigate, useParams, \
    useSearchParams } from \"@remix-run/react\";\nimport { useState } from \"react\";\nimport invariant from \
    \"tiny-invariant\";\nimport sheet from \"~/a.css?url\";\n";
const LOADER: &str = "export const loader = () => json({ a: 1 });";
const GIVEN: &str = "Awaited<ReturnType<typeof loader>>";

fn project(files: &[(&str, &str)]) -> Migrated {
    let file = |(path, text): &(&str, &str)| File { path: (*path).to_owned(), text: (*text).to_owned() };
    migrate(&files.iter().map(file).collect::<Vec<_>>())
}

/// What the file at `from` becomes with `code`, without its imports, and the report.
#[track_caller]
fn made(from: &str, code: &str) -> (String, String) {
    let made = project(&[(from, &format!("{IMPORTS}\n{code}\n"))]);
    let [file] = made.files.as_slice() else { panic!("{:?}", made.files) };
    let own = file.text.lines().filter(|line| !line.starts_with("import ")).collect::<Vec<_>>().join("\n");
    (own.trim().to_owned(), made.report.markdown())
}

#[track_caller]
fn becomes(from: &str, code: &str, expected: &str) {
    let (text, report) = made(from, code);
    assert!(!report.contains("to finish"), "{report}\n{text}");
    assert_eq!(text, expected, "{report}");
}

#[track_caller]
fn left(from: &str, code: &str, why: &str) {
    let (text, report) = made(from, code);
    assert!(report.contains(why), "{report}\n{text}");
}

const PAGE: &str = "app/routes/a.$id.tsx";
const ENDPOINT: &str = "app/routes/a.$id.ts";

/// The body of the `loader` of a page.
#[track_caller]
fn loader(body: &str, expected: &str) {
    let code = |name: &str, params: &str, body: &str| {
        format!(
            "export async function {name}({params}) {{\n  {body}\n}}\n\nexport default function Page() {{\n  return <p />;\n}}"
        )
    };
    let (text, report) = made(PAGE, &code("loader", "{ request, params }: Args", body));
    assert!(!report.contains("to finish"), "{report}\n{text}");
    let params = if expected.contains("ctx.") { "ctx: Ctx<{ id: string }>" } else { "" };
    let expected = code("loader", params, expected).replace("Page() {", "Page(): JSX.Element {");
    assert_eq!(text, expected);
}

#[track_caller]
fn left_loader(body: &str, why: &str) {
    let code =
        format!("export async function loader({{ params }}) {{\n  {body}\n}}\nexport default function Page() {{}}");
    left(PAGE, &code, why);
}

/// The element of a page with a `loader`.
#[track_caller]
fn page(before: &str, element: &str, props: &str, expected: &str) {
    let code = format!("{LOADER}\n\nexport default function Page() {{\n  {before}return {element};\n}}");
    let head = "export const loader = () => ({ a: 1 });\n\nexport default function Page(";
    becomes(PAGE, &code, &format!("{head}{props}): JSX.Element {{\n  {expected};\n}}"));
}

#[track_caller]
fn left_page(before: &str, element: &str, why: &str) {
    left(PAGE, &format!("{LOADER}\nexport default function Page() {{\n  {before}return {element};\n}}"), why);
}

#[test]
fn a_loader_gives_the_data_of_its_page() {
    loader("return json(params.id);", "return ctx.params.id;");
    loader("return answer({ a: new URL(request.url).search });", "return { a: ctx.url.search };");
    loader("invariant(params.id, \"no id\");\n  return params;", "return ctx.params;");
    loader("return redirect(\"/b\");", "return ctx.redirect(\"/b\");");
    loader("throw redirect(\"/b\", 301);", "return ctx.redirect(\"/b\", 301);");
    loader("throw redirect(`/${params.id}`, { status: 303 });", "return ctx.redirect(`/${ctx.params.id}`, 303);");
    left_loader("return json(1, { headers: {} });", "gives only its data");
    left_loader("return redirect(\"/b\", { headers: {} });", "it uses its parameters in a way");
    left_loader("[1].map(() => redirect(params.id));", "it is the function of the route that returns a redirect");
    left_loader("return createCookie(\"a\");", "it uses something of React or of its framework");
}

#[test]
fn an_answer_that_is_thrown_is_an_error() {
    let missing = "throw new HttpError(404, \"Not Found\");";
    loader("throw new Response(null, { status: 404 });", missing);
    loader("throw new Response(null, { status: 404, statusText: \"Not Found\" });", missing);
    loader("throw json(\"Not Found\", { status: 404 });", missing);
    loader("throw answer(`No ${params.id}`, 404);", "throw new HttpError(404, `No ${ctx.params.id}`);");
    for (status, text) in [
        (400, "Bad Request"),
        (401, "Unauthorized"),
        (403, "Forbidden"),
        (409, "Conflict"),
        (429, "Too Many Requests"),
        (500, "Internal Server Error"),
        (418, ""),
    ] {
        let own = format!("throw new HttpError({status}, \"{text}\");");
        loader(&format!("throw new Response(null, {{ status: {status} }});"), &own);
    }
    loader("throw new TypeError(\"a\");", "throw new TypeError(\"a\");");
    for thrown in ["json({ a: 1 }, 404)", "json(\"a\", { headers })", "new Response(\"a\")", "json(\"a\", { ...init })"]
    {
        left_loader(&format!("throw {thrown};"), "rt throws an `HttpError`");
    }
}

#[test]
fn a_page_gets_its_data_and_the_context() {
    let data = format!("{{ data }}: {{ data: {GIVEN} }}");
    let both = format!("{{ data, ctx }}: {{ data: {GIVEN}; ctx: Ctx<{{ id: string }}> }}");
    let context = "{ ctx }: { ctx: Ctx<{ id: string }> }";
    page(
        "const { a } = useLoaderData<typeof loader>();\n  ",
        "<p>{a}</p>",
        &data,
        "const { a } = data;\n  return <p>{a}</p>",
    );
    page("const data = useLoaderData<typeof loader>();\n  ", "<p>{data.a}</p>", &data, "return <p>{data.a}</p>");
    let before = "const own = useLoaderData();\n  const { id } = useParams();\n  ";
    page(before, "<p />", &both, "const own = data;\n  const { id } = ctx.params;\n  return <p />");
    page("", "<p>{useLocation().pathname}</p>", context, "return <p>{ctx.url.pathname}</p>");
    let before = "const [query] = useSearchParams();\n  ";
    page(before, "<p />", context, "const query = ctx.url.searchParams;\n  return <p />");
    left_page("const own = useLoaderData();\n  const data = 1;\n  ", "<p />", "it has something else called `data`");
    left_page("const [query, set] = useSearchParams();\n  ", "<p />", "it uses something of React or of its framework");
    left_page("const own = useActionData();\n  ", "<p />", "it uses something of React or of its framework");
    left_page("const [a, setA] = useState(1);\n  ", "<p />", "a page of rt runs in the server");
    let code = "export default function Page() {\n  return <p>{useLoaderData()}</p>;\n}";
    left(PAGE, code, "its `loader` is not converted");
    let inside = format!(
        "{LOADER}\nfunction Part() {{\n  return <p>{{useLoaderData()}}</p>;\n}}\nexport default function Page() {{}}"
    );
    left(PAGE, &inside, "only the page and the layout");
}

#[test]
fn a_page_that_may_redirect_has_the_other_data() {
    let code = "export function loader() {\n  return a ? 1 : redirect(\"/\");\n}\n\nexport default function Page() {\n  return useLoaderData();\n}";
    let (text, report) = made(PAGE, code);
    assert!(text.contains(&format!("data: Exclude<{GIVEN}, Response>")), "{text}\n{report}");
}

#[test]
fn an_action_is_the_post_of_its_address() {
    let action = |body: &str| {
        format!("export const action: ActionFunction = async ({{ request, params }}) => {{\n  {body}\n}};")
    };
    let post = |body: &str| format!("export const POST = async (ctx: Ctx<{{ id: string }}>) => {{\n  {body}\n}};");
    let of_page = |code: &str, element: &str| {
        format!("{code}\n\nexport default function Page(){element} {{\n  return <p />;\n}}")
    };
    for (body, expected) in [
        (
            "await request.formData();\n  return redirect(\"/a\");",
            "await ctx.req.formData();\n  return ctx.redirect(\"/a\");",
        ),
        ("return null;", "return ctx.redirect(ctx.url, 303);"),
        ("return new Response(params.id);", "return new Response(ctx.params.id);"),
    ] {
        becomes(PAGE, &of_page(&action(body), ""), &of_page(&post(expected), ": JSX.Element"));
    }
    left(PAGE, &of_page(&action("return json({ errors });"), ""), "`formAction`");
    becomes(
        ENDPOINT,
        &action("return json(params.id, 201);"),
        &post("return ctx.json(ctx.params.id, { status: 201 });"),
    );
    let init = "return ctx.json(1, { headers });";
    becomes(ENDPOINT, &action("return json(1, { headers });"), &post(init));
    left(ENDPOINT, &action("return json(request.method);"), "it is for several methods");
    left(ENDPOINT, "export function action(args) {}", "its parameters are not the ones");
    left(ENDPOINT, "export function loader({ context }) {}", "its parameters are not the ones");
}

#[test]
fn a_layout_asks_for_its_data() {
    let from = "app/root.tsx";
    let head = "export default async function App({ children }: { children: JSX.Element }): Promise<JSX.Element> {";
    let code = format!(
        "{LOADER}\n\nexport default function App() {{\n  const {{ a }} = useLoaderData();\n  return <p><Outlet /></p>;\n}}"
    );
    let data = "const loader = () => ({ a: 1 });";
    becomes(
        from,
        &code,
        &format!("{data}\n\n{head}\n  const {{ a }} = await loader();\n  return <p>{{children}}</p>;\n}}"),
    );
    let code = "export const loader = ({ request }) => json(request.url);\n\nconst App = () => <p a={useLoaderData()}><Outlet /></p>;\nexport default App;";
    let (text, _) = made(from, code);
    assert!(text.contains("const App = async ({ children, ctx }"), "{text}");
    assert!(text.contains("<p a={await loader(ctx)}>{children}</p>"), "{text}");
    left(
        from,
        "export const loader = () => redirect(\"/\");\nexport default function App() {}",
        "a layout of rt has no `loader`",
    );
}

#[test]
fn the_document_is_the_first_layout() {
    let from = "app/root.tsx";
    let shell = "export function Layout({ children }: Props) {\n  return <html><head><Meta /><Links /></head><body>{children}<Scripts /></body></html>;\n}";
    let own = "export default function Layout({ children }: { children: JSX.Element }): JSX.Element {\n  return <html><head></head><body>{children}</body></html>;\n}";
    becomes(from, &format!("{shell}\n\nexport default function App() {{\n  return <Outlet />;\n}}"), own);
    becomes(from, &format!("{shell}\n\nexport default () => <Outlet />;"), own);
    let arrow = "export const Layout = ({ children }) => <p>{children}</p>;\n\nexport default function App() {\n  return <Outlet />;\n}";
    becomes(from, arrow, "export default ({ children }: { children: JSX.Element }): JSX.Element => <p>{children}</p>;");
    for inside in ["return <p><Outlet /></p>;", "const a = 1;\n  return <Outlet />;"] {
        let code = format!("{shell}\nexport default function App() {{\n  {inside}\n}}");
        left(from, &code, "the layout of rt is one component");
    }
    left(
        from,
        "export default function App() {\n  return <Outlet context={1} />;\n}",
        "only a layout has the page inside",
    );
    left(PAGE, "export default function Page() {\n  return <Outlet />;\n}", "only a layout has the page inside");
}

#[test]
fn the_links_are_imports_and_elements() {
    let from = "app/root.tsx";
    let app = |inside: &str| format!("export default function App() {{\n  return <head>{inside}</head>;\n}}");
    let links = |list: &str| format!("export const links = () => [{list}];\n{}", app("<Links />"));
    let icon = "{ rel: \"icon\", href: \"/a.png\" }";
    let (text, report) = made(from, &links(&format!("{{ rel: \"stylesheet\", href: sheet }}, {icon}")));
    assert!(!report.contains("to finish"), "{report}");
    assert!(text.contains("<head><link rel=\"icon\" href=\"/a.png\" /></head>"), "{text}");
    for list in ["...more", "{ rel: \"icon\", href: icon }", "{ rel }"] {
        left(from, &links(list), "rt has no `links`");
    }
    left(from, &format!("export const links = () => [{icon}];\n{}", app("a")), "rt has no `links`");
    left(from, &format!("export const links = (a) => [];\n{}", app("a")), "rt has no `links`");
}

#[test]
fn a_style_sheet_is_an_import_without_a_name() {
    let code = "export const links = () => [{ rel: \"stylesheet\", href: sheet }];\nexport default function Page() {}";
    let made = project(&[(PAGE, &format!("{IMPORTS}{code}\n"))]);
    assert!(made.files[0].text.contains("import \"../../app/a.css\";\n"), "{}", made.files[0].text);
    assert_eq!(made.copies.get("app/a.css").map(String::as_str), Some("src/app/a.css"));
}

#[test]
fn the_list_of_the_head_is_an_object() {
    let page = "export default function Page() {\n  return <p />;\n}";
    let meta = |params: &str, list: &str| {
        format!("export const meta: MetaFunction = ({params}) => {{\n  return [{list}];\n}};\n\n{page}")
    };
    let now = page.replace("Page()", "Page(): JSX.Element");
    let list = "{ title: `Book ${params.id}` }, { name: \"description\", content: \"b\" }, { property: \"og:url\", content: \"/c\" }";
    let fields = "    title: `Book ${ctx.params.id}`,\n    description: \"b\",\n    openGraph: { url: \"/c\" },\n";
    let own = format!(
        "export async function generateMetadata(ctx: Ctx<{{ id: string }}>): Promise<Metadata> {{\n  return {{\n{fields}  }};\n}}"
    );
    becomes(PAGE, &meta("{ params }", list), &format!("{own}\n\n{now}"));
    let own = "export const metadata: Metadata = {\n  title: \"a\",\n};";
    becomes(PAGE, &meta("", "{ title: \"a\" }"), &format!("{own}\n\n{now}"));
    for list in [
        "{ charSet: \"a\" }",
        "{ name: \"keywords\", content: \"a\" }",
        "...all",
        "{ name, content: \"a\" }",
        "{ name: a, content: b }",
    ] {
        left(PAGE, &meta("", list), "`metadata` of rt has a field for each thing");
    }
    left(PAGE, &meta("{ data }", "{ title: data.a }"), "`generateMetadata` of rt gets only `ctx`");
    left(PAGE, &meta("args", "{ title: \"a\" }"), "`generateMetadata` of rt gets only `ctx`");
    left(PAGE, &format!("export const meta = 1;\n{page}"), "`metadata` of rt has a field for each thing");
}

#[test]
fn an_element_of_remix_is_one_of_html() {
    page("", "<Link to=\"/a\" prefetch=\"intent\" replace>a</Link>", "", "return <a href=\"/a\">a</a>");
    page("", "<Link to={`https://a.b/${c}`}>a</Link>", "", "return <a href={`https://a.b/${c}`}>a</a>");
    page(
        "",
        "<Form method=\"post\" reloadDocument><input /></Form>",
        "",
        "return <form method=\"post\"><input /></form>",
    );
    page("", "<p>{a && <Scripts />}</p>", "", "return <p>{a && null}</p>");
    for to in ["\"../a\"", "{a.id}", "{`a/${b}`}"] {
        left_page("", &format!("<Link to={to}>a</Link>"), "write the address from the root");
    }
    left_page("", "<NavLink to=\"/a\">a</NavLink>", "rt has no link that says whether");
    left_page("", "<Form method=\"delete\" />", "the methods `get` and `post`");
    left_page("", "<Form navigate={false} />", "it uses something of React or of its framework");
}

#[test]
fn a_component_with_a_state_or_a_handler_is_an_island() {
    let from = "app/components/a.tsx";
    let head = |name: &str, inside: &str| format!("export function {name}() {{\n  {inside}\n}}");
    let island = |name: &str, inside: &str| format!("export const {name} = island(() => {{\n  {inside}\n}});");
    let go = |to: &str| format!("return <p onClick={{() => navigate({to})}} />;");
    let hook = "const navigate = useNavigate();\n  ";
    for (given, now) in [("\"/a\"", "\"/a\""), ("\"/a\", { replace: true }", "\"/a\", { replace: true }")] {
        becomes(from, &head("A", &format!("{hook}{}", go(given))), &island("A", &go(now)));
    }
    left(from, &head("A", &format!("{hook}{}", go("-1"))), "of the router of the browser");
    left(from, &head("A", &format!("{hook}{}", go("\"/a\", { state }"))), "of the router of the browser");
    left(
        from,
        &head("A", "const go = useNavigate();\n  return <p />;"),
        "it uses something of React or of its framework",
    );
    // One that uses a part with a handler goes with it to the browser.
    let part = "function Part() {\n  return <p onClick={go} />;\n}";
    let (text, _) = made(from, &format!("{part}\n\n{}", head("A", "return <Part />;")));
    assert_eq!(text, format!("{part}\n\n{}", island("A", "return <Part />;")));
    left(
        PAGE,
        &format!("{part}\n{}", head("A", "return <p />;").replace("export", "export default")),
        "a page of rt runs in the server",
    );
    becomes(from, &head("A", "return <p />;"), &head("A", "return <p />;"));
}

#[test]
fn the_other_functions_of_a_route_are_left() {
    let page = "export default function Page() {}";
    left(PAGE, &format!("export function ErrorBoundary() {{}}\n{page}"), "write an `_error.tsx`");
    for name in ["headers", "shouldRevalidate", "clientLoader", "clientAction", "HydrateFallback", "handle"] {
        left(PAGE, &format!("export function {name}() {{}}\n{page}"), "rt has no such function of a route");
    }
    left("app/entry.server.tsx", "export default function handle() {}", "rt starts the server and the browser itself");
    left("app/routes/($lang).a.tsx", page, "write a file for each address");
}

#[test]
fn the_rest_of_an_address_has_a_name() {
    let code = "export const loader = ({ params }) => new Response(params[\"*\"]);";
    let own = "export const GET = (ctx: Ctx<{ splat: string[] }>) => new Response(ctx.params.splat.join(\"/\"));";
    becomes("app/routes/files.$.ts", code, own);
}

#[test]
fn the_address_of_a_layout_alone_has_a_page() {
    let page = "export default function Page() {}\n";
    let made = project(&[("app/routes/a.tsx", page), ("app/routes/a.b.tsx", page)]);
    let paths: Vec<&str> = made.files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(paths, ["src/routes/a/_layout.tsx", "src/routes/a/b.tsx", "src/routes/a/index.tsx"]);
    assert!(made.files[2].text.contains("return <></>;"));
}
