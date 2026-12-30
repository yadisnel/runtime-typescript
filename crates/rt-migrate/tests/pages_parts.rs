//! What each construct of the Pages Router of Next.js becomes, and why some are left (070 FR-002).

use rt_migrate::{File, next::migrate};

/// A file with imports of all the names that the bodies of the tests use.
const IMPORTS: &str = "import type { GetServerSideProps, GetStaticPaths, GetStaticProps, InferGetServerSidePropsType, \
    NextApiRequest, NextApiResponse, NextPage } from \"next\";\nimport type { AppProps } from \"next/app\";\nimport { \
    Head as Top, Html, Main, NextScript } from \"next/document\";\nimport Head from \"next/head\";\nimport Router, { \
    useRouter } from \"next/router\";\nimport Script from \"next/script\";\nimport { useState } from \"react\";\n";

const PAGE: &str = "pages/a/[id].tsx";
const API: &str = "pages/api/a/[id].ts";

/// What the file at `from` becomes with `code`, without its imports, and the report.
#[track_caller]
fn made(from: &str, code: &str) -> (String, String) {
    let file = File { path: from.to_owned(), text: format!("{IMPORTS}\n{code}\n") };
    let made = migrate(&[file]);
    // The other one is the document, when the test does not have it.
    let own = made.files.iter().find(|file| file.path != "src/routes/_layout.tsx" || from.contains("_document"));
    let own: Vec<&str> = own.expect("a file").text.lines().filter(|line| !line.starts_with("import ")).collect();
    (own.join("\n").trim().to_owned(), made.report.markdown())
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

/// The body of `getServerSideProps`, which takes `param`.
#[track_caller]
fn loader(param: &str, body: &str, expected: &str) {
    let params = if expected.contains("ctx.") { "ctx: Ctx<{ id: string }>" } else { "" };
    let code = format!("export async function getServerSideProps({param}) {{\n  {body}\n}}");
    becomes(PAGE, &code, &format!("export async function loader({params}) {{\n  {expected}\n}}"));
}

#[track_caller]
fn left_loader(param: &str, body: &str, why: &str) {
    left(PAGE, &format!("export async function getServerSideProps({param}) {{\n  {body}\n}}"), why);
}

/// The handler of an API with that body.
#[track_caller]
fn answers(body: &str, method: &str, expected: &str) {
    let code = format!("export default function handler(req: NextApiRequest, res: NextApiResponse) {{\n  {body}\n}}");
    let params = if expected.contains("ctx") { "ctx: Ctx<{ id: string }>" } else { "" };
    let (word, returns) = if expected.contains("await ") { ("async ", "Promise<Response>") } else { ("", "Response") };
    becomes(API, &code, &format!("export {word}function {method}({params}): {returns} {{\n  {expected}\n}}"));
}

#[track_caller]
fn left_handler(body: &str, why: &str) {
    left(API, &format!("export default function handler(req: NextApiRequest, res: NextApiResponse) {{ {body} }}"), why);
}

#[test]
fn the_function_of_the_data_is_the_loader() {
    loader("", "return { props: { a: 1 } };", "return { a: 1 };");
    loader("{ params }", "return { props: params };", "return ctx.params;");
    loader("{ params }", "return { props: { id: params!.id } };", "return { id: ctx.params.id };");
    loader("context", "return { props: { id: context.params?.id as string } };", "return { id: ctx.params.id };");
    loader(
        "ctx",
        "const { id } = ctx.params as { id: string };\n  return { props: { id } };",
        "const { id } = ctx.params;\n  return { id };",
    );
    loader("", "const props = { a: 1 };\n  return { props };", "const props = { a: 1 };\n  return props;");
    loader("", "const a = [1];\n  return { props: JSON.parse(JSON.stringify(a)) };", "const a = [1];\n  return a;");
    loader("", "return { props: JSON.parse(\"1\") };", "return JSON.parse(\"1\");");
}

#[test]
fn a_redirect_and_a_page_that_is_not_there_are_not_data() {
    loader("", "return { notFound: true };", "throw new HttpError(404, \"Not Found\");");
    let to = |rest: &str| format!("return {{ redirect: {{ destination: \"/b\", {rest} }} }};");
    let made = |status: &str| format!("return ctx.redirect(\"/b\", {status});");
    loader("", &to("permanent: false"), &made("307"));
    loader("", &to("permanent: true"), &made("308"));
    loader("", &to("statusCode: 303"), &made("303"));
}

#[test]
fn the_context_is_ctx() {
    let of = |own: &str, expected: &str| {
        loader(
            "{ query, req, resolvedUrl }",
            &format!("return {{ props: {{ a: {own} }} }};"),
            &format!("return {{ a: {expected} }};"),
        );
    };
    of("query.id", "ctx.params.id");
    of("query.q", "(ctx.url.searchParams.get(\"q\") ?? undefined)");
    of("query.q as string", "(ctx.url.searchParams.get(\"q\") ?? \"\")");
    of("req.cookies.theme", "ctx.cookies.get(\"theme\")");
    of("req.cookies[\"a-b\"]", "ctx.cookies.get(\"a-b\")");
    of("req.headers[\"user-agent\"]", "(ctx.headers.get(\"user-agent\") ?? undefined)");
    of("req.method", "ctx.method");
    of("req.url", "`${ctx.url.pathname}${ctx.url.search}`");
    of("resolvedUrl", "`${ctx.url.pathname}${ctx.url.search}`");
    loader(
        "{ res }",
        "res.setHeader(\"cache-control\", \"no-store\");\n  return { props: { a: 1 } };",
        "ctx.header(\"cache-control\", \"no-store\");\n  return { a: 1 };",
    );
    loader(
        "context",
        "const { id, page = \"1\" } = context.query;\n  return { props: { id, page } };",
        "const id = ctx.params.id;\n  const page = ctx.url.searchParams.get(\"page\") ?? \"1\";\n  return { id, page };",
    );
}

#[test]
fn what_the_loader_does_not_have_is_left() {
    let data = "return { props: { a: 1 } };";
    left_loader("{ locale }", data, "its parameters are not the ones");
    left_loader("{ res }", &format!("res.statusCode = 404;\n  {data}"), "it uses its parameters in a way");
    left_loader("context", "return { props: read(context) };", "it uses its parameters in a way");
    left_loader("context", "return { props: { a: context.req } };", "it uses its parameters in a way");
    left_loader("{ req }", "return { props: { a: req.socket.x } };", "it uses its parameters in a way");
    left_loader("", "return read();", "a `loader` returns its data");
    left_loader("", "return { ...read() };", "a `loader` returns its data");
    left_loader("", "return { props: {}, revalidate: SECONDS };", "a `loader` returns its data");
    left_loader("", "return { redirect: TO };", "a `loader` returns its data");
    left(PAGE, "export const getStaticProps = () => read();", "a `loader` returns its data");
    left(PAGE, "export const getStaticProps = () => ({ notFound: true });", "a `loader` returns its data");
}

#[test]
fn a_page_with_static_data_is_made_before() {
    let page = |more: &str| {
        format!("export const getStaticProps: GetStaticProps<Props> = async () => ({{ props: {{ a: 1 }}{more} }});")
    };
    let made = |setting: &str| format!("export const {setting};\n\nexport const loader = async () => ({{ a: 1 }});");
    becomes(PAGE, &page(""), &made("prerender = true"));
    becomes(PAGE, &page(", revalidate: false"), &made("prerender = true"));
    becomes(PAGE, &page(", revalidate: 60"), &made("revalidate = \"60s\""));
}

#[test]
fn the_type_that_a_function_satisfies_is_not_needed() {
    let code =
        "export const getStaticProps = (async () => {\n  return { props: { a: 1 } };\n}) satisfies GetStaticProps;";
    let made = "export const prerender = true;\n\nexport const loader = async () => {\n  return { a: 1 };\n};";
    becomes(PAGE, code, made);
}

#[test]
fn the_paths_are_the_parameters_of_each_address() {
    let made = |body: &str| format!("export async function paths(): Promise<{{ id: string }}[]> {{\n  {body}\n}}");
    let paths = |body: &str| format!("export async function getStaticPaths() {{\n  {body}\n}}");
    becomes(
        PAGE,
        &paths("return { paths: ALL.map((id) => ({ params: { id } })), fallback: false };"),
        &made("return ALL.map((id) => ({ id }));"),
    );
    becomes(PAGE, &paths("return { paths: [], fallback: \"blocking\" };"), &made("return [];"));
    becomes(
        PAGE,
        "export const getStaticPaths: GetStaticPaths = () => ({ paths: [{ params: { id: \"a\" } }], fallback: false });",
        "export const paths = (): { id: string }[] => [{ id: \"a\" }];",
    );
    left(PAGE, &paths("return { paths: [\"/a/1\"], fallback: false };"), "`paths` of rt gives the parameters");
    left(PAGE, &paths("return read();"), "`paths` of rt gives the parameters");
}

#[test]
fn the_props_of_a_page_are_its_data() {
    let data = "export const getServerSideProps = async () => ({ props: { a: 1 } });\n\n";
    let loader = "export const loader = async () => ({ a: 1 });\n\n";
    let page = |own: &str, expected: &str| {
        let head = "type Props = { a: number };\n\n";
        becomes(PAGE, &format!("{data}{head}{own}"), &format!("{loader}{head}{expected}"));
    };
    page(
        "export default function Page({ a }: Props) {\n  return <p>{a}</p>;\n}",
        "export default function Page({ data: { a } }: { data: Props }): JSX.Element {\n  return <p>{a}</p>;\n}",
    );
    page(
        "const Page: NextPage<Props> = (props) => <p>{props.a}</p>;\n\nexport default Page;",
        "const Page = ({ data: props }: { data: Props }): JSX.Element => <p>{props.a}</p>;\n\nexport default Page;",
    );
    let given = "Awaited<ReturnType<typeof loader>>";
    for ty in [": InferGetServerSidePropsType<typeof getServerSideProps>", ""] {
        becomes(
            PAGE,
            &format!("{data}export default function Page({{ a }}{ty}) {{\n  return <p>{{a}}</p>;\n}}"),
            &format!(
                "{loader}export default function Page({{ data: {{ a }} }}: {{ data: {given} }}): JSX.Element {{\n  return <p>{{a}}</p>;\n}}"
            ),
        );
    }
    left(PAGE, "export default function Page({ a }: Props) { return <p>{a}</p>; }", "what its `loader` gives");
    left(
        PAGE,
        "const Page = () => <p />;\nPage.getInitialProps = () => 1;\nexport default Page;",
        "no `getInitialProps`",
    );
}

#[test]
fn the_router_of_a_page_is_ctx() {
    let page = |own: &str, expected: &str| {
        let made = format!(
            "export default function Page({{ ctx }}: {{ ctx: Ctx<{{ id: string }}> }}): JSX.Element {{\n  return <p>{{{expected}}}</p>;\n}}"
        );
        let code =
            format!("export default function Page() {{\n  const router = useRouter();\n  return <p>{{{own}}}</p>;\n}}");
        becomes(PAGE, &code, &made);
    };
    page("router.query.id", "ctx.params.id");
    page("router.query.q", "(ctx.url.searchParams.get(\"q\") ?? undefined)");
    page("router.asPath", "`${ctx.url.pathname}${ctx.url.search}`");
    left(
        PAGE,
        "export default function Page() {\n  const router = useRouter();\n  return <p>{router.locale}</p>;\n}",
        "rt has `navigate` only",
    );
}

#[test]
fn a_component_with_a_state_or_a_handler_is_an_island() {
    let button = "components/go.tsx";
    let code = |before: &str, own: &str| {
        format!("export function Go() {{\n  {before}return <button onClick={{() => {own}}}>Go</button>;\n}}")
    };
    let made = |own: &str| {
        format!("export const Go = island(() => {{\n  return <button onClick={{() => {own}}}>Go</button>;\n}});")
    };
    let page = File { path: "pages/index.tsx".to_owned(), text: "export default () => <p />;\n".to_owned() };
    let island = |before: &str, own: &str, expected: &str| {
        let file = File { path: button.to_owned(), text: format!("{IMPORTS}\n{}\n", code(before, own)) };
        let files = migrate(&[file, page.clone()]).files;
        let go = files.iter().find(|file| file.path == "src/components/go.tsx").expect("the island");
        assert!(go.text.ends_with(&format!("{}\n", made(expected))), "{}", go.text);
    };
    island("const router = useRouter();\n  ", "router.push(\"/b\")", "navigate(\"/b\")");
    island("", "Router.replace(\"/b\")", "navigate(\"/b\", { replace: true })");
    left(
        PAGE,
        "export default function Page() {\n  const [a] = useState(0);\n  return <p>{a}</p>;\n}",
        "move this component to a file of its own",
    );
}

#[test]
fn the_head_of_a_page_has_components() {
    let page = |own: &str, expected: &str| {
        becomes(
            PAGE,
            &format!("export default function Page() {{\n  return {own};\n}}"),
            &format!("export default function Page(): JSX.Element {{\n  return {expected};\n}}"),
        );
    };
    page("<Head><title>A</title></Head>", "<><Title>A</Title></>");
    page(
        "<Head><meta charSet=\"utf-8\" key=\"a\" /><link rel=\"icon\" href=\"/a.png\" /></Head>",
        "<Head><Meta charset=\"utf-8\" /><link rel=\"icon\" href=\"/a.png\" /></Head>",
    );
    page("<Head>{TAGS}</Head>", "<Head>{TAGS}</Head>");
    page("<Script src=\"/a.js\" strategy=\"lazyOnload\" />", "<Script src=\"/a.js\" strategy=\"lazyOnload\" />");
    page(
        "(\n    <main>\n      <Head>\n        <title>A</title>\n      </Head>\n      <title>B</title>\n    </main>\n  )",
        "(\n    <main>\n        <Title>A</Title>\n      <title>B</title>\n    </main>\n  )",
    );
}

#[test]
fn what_goes_around_the_pages_has_them_inside() {
    let app = |own: &str| {
        format!("export default function App({{ Component, pageProps }}: AppProps) {{\n  return {own};\n}}")
    };
    let made = |own: &str| {
        format!(
            "export default function App({{ children }}: {{ children: JSX.Element }}): JSX.Element {{\n  return {own};\n}}"
        )
    };
    becomes("pages/_app.tsx", &app("<main><Component {...pageProps} /></main>"), &made("<main>{children}</main>"));
    becomes("pages/_app.tsx", &app("<Component {...pageProps} />"), &made("children"));
    becomes("pages/_app.tsx", &app("<><Component {...pageProps} /></>"), &made("<>{children}</>"));
    left("pages/_app.tsx", &app("<Component {...pageProps} a={1} />"), "each page of rt has its own data");
    left(
        "pages/_app.tsx",
        &app("<User is={pageProps.user}><Component {...pageProps} /></User>"),
        "it uses its parameters",
    );
    left(
        "pages/_app.tsx",
        "export default function App({ Component, router }: AppProps) { return <Component />; }",
        "its parameters are not",
    );
}

#[test]
fn the_document_is_the_layout() {
    let document = |head: &str, own: &str| {
        becomes(
            "pages/_document.tsx",
            &format!(
                "export default function Document() {{\n  return <Html lang=\"es\">{head}<body><Main /><NextScript /></body></Html>;\n}}"
            ),
            &format!(
                "export default function Document({{ children }}: {{ children: JSX.Element }}): JSX.Element {{\n  return <html lang=\"es\"><head><meta \
                charset=\"utf-8\" /><meta name=\"viewport\" content=\"width=device-width\" />{own}</head><body>{{children}}</body></html>;\n}}"
            ),
        );
    };
    document("<Top />", "");
    document("<Top><link rel=\"icon\" href=\"/a.png\" /></Top>", "<link rel=\"icon\" href=\"/a.png\" />");
    let class = "import Document from \"next/document\";\nexport default class Own extends Document {}";
    left("pages/_document.tsx", class, "it uses something of React or of its framework");
}

#[test]
fn a_handler_is_the_function_of_its_method() {
    answers(
        "res.status(200).json({ id: req.query.id });",
        "GET",
        "return ctx.json({ id: ctx.params[\"id\"] }, { status: 200 });",
    );
    answers(
        "const { id } = req.query;\n  res.json({ id });",
        "GET",
        "const { id } = ctx.params;\n  return ctx.json({ id });",
    );
    answers(
        "const { id } = req.query as { id: string };\n  res.json({ id });",
        "GET",
        "const { id } = ctx.params;\n  return ctx.json({ id });",
    );
    answers(
        "res.json({ q: req.query.q as string });",
        "GET",
        "return ctx.json({ q: (ctx.url.searchParams.get(\"q\") ?? \"\") });",
    );
    answers("res.json({ at: req.url });", "GET", "return ctx.json({ at: `${ctx.url.pathname}${ctx.url.search}` });");
    answers("res.json(req.body as Item);", "POST", "return ctx.json((await ctx.body<Item>()));");
    answers("res.redirect(\"/b\");", "GET", "return ctx.redirect(\"/b\", 307);");
    answers("res.redirect(301, \"/b\");", "GET", "return ctx.redirect(\"/b\", 301);");
    answers("res.status(405).end(\"No\");", "GET", "return ctx.text(\"No\", { status: 405 });");
    answers(
        "if (req.method === \"PUT\") return res.json(1);\n  res.end();",
        "PUT",
        "if (ctx.method === \"PUT\") return ctx.json(1);\n  return ctx.status(200);",
    );
}

#[test]
fn a_handler_of_several_methods_is_the_function_of_each_one() {
    let body = "if (req.method === \"GET\") {\n    return res.json(1);\n  }\n  if (req.method !== \"POST\") {\n    \
        res.setHeader(\"Allow\", [\"GET\", \"POST\"]);\n    return res.status(405).end();\n  }\n  res.json(2);";
    let made = "if (ctx.method === \"GET\") {\n    return ctx.json(1);\n  }\n  if (ctx.method !== \"POST\") {\n    \
        ctx.header(\"Allow\", [\"GET\", \"POST\"].join(\", \"));\n    return ctx.status(405);\n  }\n  return ctx.json(2);";
    let list = "(ctx: Ctx<{ id: string }>): Response";
    for (name, before, after) in [
        ("handler", "export default async (req, res) => {", "};"),
        ("items", "async function items(req, res) {", "}\n\nexport default items;"),
    ] {
        becomes(
            API,
            &format!("{before}\n  {body}\n{after}"),
            &format!(
                "async function {name}{}  {made}\n}}\n\nexport const GET = {name};\nexport const POST = {name};",
                list.replace("Response", "Promise<Response> {\n")
            ),
        );
    }
}

#[test]
fn a_case_with_braces_ends_in_its_answer() {
    answers(
        "switch (req.method) {\n    case \"PUT\": {\n      res.json(1);\n      break;\n    }\n    default:\n      res.json(2);\n  }",
        "PUT",
        "switch (ctx.method) {\n    case \"PUT\": {\n      return ctx.json(1);\n    }\n    default:\n      return ctx.json(2);\n  }",
    );
}

#[test]
fn some_handlers_are_left() {
    left_handler("const { q } = req.query; res.json({ q });", "it takes several fields of the query at once");
    left_handler("res.json(req.body);", "the body needs a type");
    left_handler("req.pipe(res);", "uses the request or the response");
    left(API, "export const config = { api: { bodyParser: false } };", "rt has no such setting for a route");
    left(API, "export default wrapped(handler);", "it is not a function with a request and a response");
}

#[test]
fn both_routers_are_one_project() {
    let file = |path: &str, text: &str| File { path: path.to_owned(), text: text.to_owned() };
    let client = "import { useState } from \"react\";\n\nexport function A() {\n  const [a] = useState(0);\n  return <p>{a}</p>;\n}\n";
    let made = migrate(&[
        file(
            "app/layout.tsx",
            "export default function Layout({ children }: { children: React.ReactNode }) {\n  return <html><body>{children}</body></html>;\n}\n",
        ),
        file("app/a.tsx", client),
        file("components/a.tsx", client),
        file("pages/old.tsx", "export default function Old() {\n  return <p />;\n}\n"),
    ]);
    let paths: Vec<&str> = made.files.iter().map(|file| file.path.as_str()).collect();
    let expected = ["src/app/a.tsx", "src/components/a.tsx", "src/routes/(pages)/old.tsx", "src/routes/_layout.tsx"];
    assert_eq!(paths, expected);
    // The App Router needs the directive, and the other one does not have it.
    assert!(made.files[0].text.contains("useState") && made.files[1].text.contains("island("));
}
