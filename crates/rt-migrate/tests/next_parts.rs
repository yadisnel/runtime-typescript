//! What each construct of Next.js becomes, and why some are left.

use rt_migrate::{File, Migrated, next::migrate};

fn project(files: &[(&str, &str)]) -> Migrated {
    let file = |(path, text): &(&str, &str)| File { path: (*path).to_owned(), text: (*text).to_owned() };
    migrate(&files.iter().map(file).collect::<Vec<_>>())
}

fn text<'m>(made: &'m Migrated, path: &str) -> &'m str {
    let paths: Vec<&str> = made.files.iter().map(|file| file.path.as_str()).collect();
    let file = made.files.iter().find(|file| file.path == path);
    &file.unwrap_or_else(|| panic!("no {path} in {paths:?}")).text
}

/// A file with imports of all the names that the bodies of the tests use.
const IMPORTS: &str = "import { cookies, headers } from \"next/headers\";\nimport { notFound, permanentRedirect, redirect, \
    useRouter } from \"next/navigation\";\nimport { NextRequest, NextResponse } from \"next/server\";\nimport React, { \
    Fragment, Suspense, useCallback, useEffect, useLayoutEffect, useMemo, useReducer, useState } from \"react\";\nimport \
    Image from \"next/image\";\nimport Link from \"next/link\";\nimport { save } from \"./actions\";\n";
const ACTIONS: (&str, &str) = ("app/a/[id]/actions.ts", "\"use server\";\nexport async function save(a: string) {}\n");

/// The file at `to` made of one at `from` with `code`, all converted or not.
#[track_caller]
fn made(from: &str, to: &str, start: &str, code: &str) -> (String, String) {
    let made = project(&[ACTIONS, (from, &format!("{start}{IMPORTS}\n{code}\n"))]);
    (text(&made, to).to_owned(), made.report.markdown())
}

/// The body of a `POST`.
#[track_caller]
fn route(body: &str, expected: &str) {
    let code = format!("export async function POST(request: NextRequest, {{ params }}: Props) {{\n  {body}\n}}");
    let (text, report) = made("app/a/[id]/route.ts", "src/routes/a/[id]/index.ts", "", &code);
    assert!(!report.contains("to finish"), "{report}");
    let own = text.split_once("POST(").unwrap_or_else(|| panic!("{text}")).1;
    let own = own.split_once("): Promise<Response> {\n  ").unwrap_or_else(|| panic!("{text}")).1;
    assert_eq!(own, format!("{expected}\n}}\n"));
}

/// Why something is left in the file `from`.
#[track_caller]
fn left(from: &str, to: &str, start: &str, code: &str, why: &str) {
    let (text, report) = made(from, to, start, code);
    assert!(report.contains(why), "{report}\n{text}");
    assert!(text.contains(code), "{text}");
}

#[track_caller]
fn left_route(body: &str, why: &str) {
    let code = format!("export async function POST(request: NextRequest, {{ params }}: Props) {{\n  {body}\n}}");
    left("app/a/[id]/route.ts", "src/routes/a/[id]/index.ts", "", &code, why);
}

/// The elements of a page.
#[track_caller]
fn page(element: &str, expected: &str) {
    let code = format!("export default function Page() {{\n  return {element};\n}}");
    let (text, report) = made("app/a/[id]/page.tsx", "src/routes/a/[id]/index.tsx", "", &code);
    assert!(!report.contains("to finish"), "{report}");
    assert!(text.ends_with(&format!("  return {expected};\n}}\n")), "{text}");
}

/// The body of an island.
#[track_caller]
fn island(body: &str, expected: &str) {
    let code = format!("export function Box() {{\n  {body}\n}}");
    let (text, report) = made("app/a/[id]/box.tsx", "src/app/a/[id]/box.tsx", "\"use client\";\n", &code);
    assert!(!report.contains("to finish"), "{report}");
    let own = text.split_once("export const Box = island(() => {\n  ").unwrap_or_else(|| panic!("{text}")).1;
    assert_eq!(own, format!("{expected}\n}});\n"));
}

#[track_caller]
fn left_island(body: &str, why: &str) {
    let code = format!("export function Box() {{\n  {body}\n}}");
    left("app/a/[id]/box.tsx", "src/app/a/[id]/box.tsx", "\"use client\";\n", &code, why);
}

#[test]
fn a_route_reads_the_request_from_its_context() {
    route("return NextResponse.json(request.method);", "return ctx.json(ctx.method);");
    route("return new NextResponse(request.nextUrl.pathname);", "return new Response(ctx.url.pathname);");
    route("return NextResponse.json((await params).id);", "return ctx.json(ctx.params.id);");
    route(
        "const h = await headers();\n  return new Response(h.get(\"a\"));",
        "const h = ctx.headers;\n  return new Response(h.get(\"a\"));",
    );
    route(
        "const a: New = await request.json();\n  return NextResponse.json(a);",
        "const a = await ctx.body<New>();\n  return ctx.json(a);",
    );
    route("return new Response(await request.text());", "return new Response(await ctx.req.text());");
}

#[test]
fn a_cookie_is_its_text() {
    route("return NextResponse.json(request.cookies.get(\"a\")?.value);", "return ctx.json(ctx.cookies.get(\"a\"));");
    route(
        "const all = await cookies();\n  all.set(\"a\", \"b\");\n  all.delete(\"c\");\n  return NextResponse.json(all.has(\"d\"));",
        "const all = ctx.cookies;\n  all.set(\"a\", \"b\");\n  all.delete(\"c\");\n  return ctx.json(all.get(\"d\") !== undefined);",
    );
    route(
        "return NextResponse.json(!(await cookies()).has(\"d\") && request.cookies.has(\"e\"));",
        "return ctx.json(ctx.cookies.get(\"d\") === undefined && (ctx.cookies.get(\"e\") !== undefined));",
    );
    left_route("return NextResponse.json(request.cookies.getAll());", "a cookie of rt is its text");
    left_route("(await cookies()).set(\"a\", \"b\", { maxAge: 1 });\n  return NextResponse.json(1);", "`expires`");
}

#[test]
fn a_call_that_throws_ends_the_route() {
    route("notFound();", "throw new HttpError(404, \"Not Found\");");
    route("redirect(\"/b\");", "return ctx.redirect(\"/b\", 307);");
    route("permanentRedirect(\"/b\");", "return ctx.redirect(\"/b\", 308);");
    route("return NextResponse.redirect(\"/b\", 303);", "return ctx.redirect(\"/b\", 303);");
    left_route("[1].forEach(() => redirect(\"/b\"));", "it uses something of React or of its framework");
}

#[test]
fn a_call_of_an_action_gives_it_the_context() {
    route("await save(\"a\");\n  return NextResponse.json(1);", "await save.call(ctx, \"a\");\n  return ctx.json(1);");
    left_island("return <p onClick={() => save(\"a\")} />;", "`useAction`");
}

#[test]
fn what_a_route_does_with_the_whole_request_is_left() {
    left_route("const body = await request.json();\n  return NextResponse.json(body);", "the body needs a type");
    left_route("const ctx = 1;\n  return NextResponse.json(ctx);", "it has something called `ctx`");
    left_route("return userAgent(request, NextRequest);", "it uses something of React or of its framework");
    let code = "export function GET(a: Request, b: Props, c: string) {}";
    left("app/a/[id]/route.ts", "src/routes/a/[id]/index.ts", "", code, "its parameters are not the ones");
}

#[test]
fn an_element_of_next_is_one_of_html() {
    page("<Link href=\"/\" replace scroll={false}>a</Link>", "<a href=\"/\">a</a>");
    page("<Image src=\"/a.png\" alt=\"a\" quality={80} />", "<img src=\"/a.png\" alt=\"a\" />");
    page("<Fragment key=\"a\"><p key=\"b\" /></Fragment>", "<><p /></>");
    page("<React.Fragment>a</React.Fragment>", "<>a</>");
    page("<Suspense fallback={<p key=\"a\" />}>a</Suspense>", "<Suspense fallback={<p />}>a</Suspense>");
    page("<p dangerouslySetInnerHTML={{ __html: html }}></p>", "<p>{unsafeHTML(html)}</p>");
    page("<form action={save}><input /></form>", "<Form action={save}><input /></Form>");
    page("<meta charSet=\"a\" key=\"b\" />", "<meta charset=\"a\" />");
    page("<input defaultValue=\"a\" suppressHydrationWarning />", "<input value=\"a\" />");
    page(
        "<path strokeWidth={2} markerHeight={1} fill=\"none\" />",
        "<path stroke-width={2} markerHeight={1} fill=\"none\" />",
    );
    page("<form action=\"/a\" {...more}>a</form>", "<form action=\"/a\" {...more}>a</form>");
}

#[test]
fn an_element_that_rt_does_not_have_is_left() {
    let left_page = |element: &str, why: &str| {
        let code = format!("export default function Page() {{\n  return {element};\n}}");
        left("app/a/[id]/page.tsx", "src/routes/a/[id]/index.tsx", "", &code, why);
    };
    let other = "it uses something of React or of its framework";
    left_page("<Image src=\"/a.png\" alt=\"a\" fill />", other);
    left_page("<Link href=\"/\" legacyBehavior>a</Link>", other);
    left_page("<React.StrictMode>a</React.StrictMode>", other);
    left_page("<p ref={own}>a</p>", other);
    left_page("<p dangerouslySetInnerHTML={html} />", other);
    left_page("<p dangerouslySetInnerHTML={{ __html: html }}>a</p>", "has no children");
}

#[test]
fn a_page_reads_the_query_and_does_not_redirect() {
    let of = |props: &str, body: &str| {
        let code = format!("export default async function Page({props}) {{\n  {body}\n  return <p>{{q}}</p>;\n}}");
        made("app/a/[id]/page.tsx", "src/routes/a/[id]/index.tsx", "", &code)
    };
    let (text, _) = of("{ searchParams }: Props", "const q = (await searchParams).q;");
    assert!(text.contains("const q = (ctx.url.searchParams.get(\"q\") ?? undefined);"), "{text}");
    let (text, _) = of("props: Props", "const { q, r = \"1\" } = await props.searchParams;");
    assert!(text.contains("\n  const q = ctx.url.searchParams.get(\"q\") ?? undefined;"), "{text}");
    let (_, report) = of("{ searchParams }: Props", "const { q, ...rest } = await searchParams;");
    assert!(report.contains("in a way that `ctx` does not have"), "{report}");
    let (_, report) = of("", "redirect(\"/b\");");
    assert!(report.contains("do it in its `loader`"), "{report}");
    let (_, report) = of("{ user }: Props", "const q = user;");
    assert!(report.contains("its parameters are not the ones"), "{report}");
}

#[test]
fn the_settings_of_a_route_are_those_of_rt() {
    let of = |code: &str| made("app/a/[id]/page.tsx", "src/routes/a/[id]/index.tsx", "", code);
    let becomes = |code: &str, expected: &str| {
        let (text, _) = of(code);
        let own: Vec<&str> = text.lines().filter(|line| !line.starts_with("import ")).collect();
        assert_eq!(own.join("\n").trim(), expected);
    };
    becomes("export const revalidate = 60;", "export const revalidate = \"60s\";");
    becomes("export const revalidate = false;", "export const prerender = true;");
    becomes("export const dynamic = \"force-static\";", "export const prerender = true;");
    becomes("export const dynamic = \"force-dynamic\";", "");
    becomes("export const runtime = \"edge\";", "");
    becomes(
        "export async function generateStaticParams() {\n  return [{ id: \"a\" }];\n}",
        "export const prerender = true;\n\nexport async function paths() {\n  return [{ id: \"a\" }];\n}",
    );
    for code in ["export const maxDuration = 5;", "export const dynamic = \"error\";"] {
        let (text, report) = of(code);
        assert!(report.contains("rt has no such setting") && text.contains(code), "{report}");
    }
    let (_, report) = of("export function generateStaticParams({ params }: Props) {\n  return [params];\n}");
    assert!(report.contains("`paths` of rt has no parameters"), "{report}");
}

#[test]
fn an_action_gets_the_context_and_one_input() {
    let of = |code: &str| {
        let text = format!("\"use server\";\nimport {{ redirect }} from \"next/navigation\";\n\n{code}\n");
        let made = project(&[("lib/actions.ts", &text)]);
        (self::text(&made, "src/lib/actions.server.ts").to_owned(), made.report.markdown())
    };
    let (text, _) = of("export const save = async (data: FormData) => redirect(data.get(\"to\") as string);");
    let action = "export const save = action(async (_: Ctx, input: { to: string }) => redirect(input.to));\n";
    assert!(text.ends_with(action), "{text}");
    let fields =
        "export async function save(data: FormData) {\n  await f(data.get(\"first-name\"), data.get(\"a\"));\n}";
    let (text, _) = of(fields);
    assert!(text.contains("input: { a: string; \"first-name\": string }"), "{text}");
    assert!(text.contains("f(input[\"first-name\"], input.a)"), "{text}");
    let (text, _) = of("export default async function () {\n  return 1;\n}");
    assert!(text.ends_with("export default action(async (_: Ctx) => {\n  return 1;\n});\n"), "{text}");
    let (_, report) = of("export async function save(a: string, b: string) {}");
    assert!(report.contains("an action of rt takes one argument"), "{report}");
    let (_, report) = of("export async function save(data: FormData) {\n  data.forEach(() => {});\n}");
    assert!(report.contains("in a way that `ctx` does not have"), "{report}");
    let (_, report) = of("export async function* save() {\n  yield 1;\n}");
    assert!(report.contains("a generator is not"), "{report}");
}

#[test]
fn what_becomes_old_is_what_the_program_says() {
    let of = |call: &str| {
        let text = format!(
            "\"use server\";\nimport {{ revalidatePath, revalidateTag }} from \"next/cache\";\n\nexport async function \
             save() {{\n  {call};\n}}\n"
        );
        let made = project(&[("lib/actions.ts", &text)]);
        (self::text(&made, "src/lib/actions.server.ts").to_owned(), made.report.markdown())
    };
    for call in [
        "revalidatePath(\"/blog\")",
        "revalidatePath(\"/blog\", \"layout\")",
        "revalidatePath(\"/blog/[slug]\", \"page\")",
        "revalidateTag(\"notes\")",
        "revalidateTag(\"notes\", \"max\")",
    ] {
        let (text, report) = of(call);
        assert!(text.contains(&format!("  await {call};\n")), "{text}\n{report}");
    }
    for call in ["revalidateTag(\"notes\", \"ours\")", "revalidateTag(\"notes\", { expire: 0 })"] {
        let (text, report) = of(call);
        assert!(report.contains("a profile of the program has another form in rt"), "{report}");
        assert!(text.contains(&format!("  {call};\n")), "{text}");
    }
}

#[test]
fn the_state_of_an_island_is_made_of_signals() {
    island(
        "const [a, setA] = useState(0);\n  return <p>{a}</p>;",
        "const [a, setA] = signal(0);\n  return <p>{a()}</p>;",
    );
    island(
        "const [a] = useState<string>();\n  return <p title={a} />;",
        "const [a] = signal<string | undefined>(undefined);\n  return <p title={a()} />;",
    );
    island(
        "const [a] = React.useState(() => 1);\n  const b = { a };\n  return <p {...b} />;",
        "const [a] = signal((() => 1)());\n  const b = computed(() => ({ a: a() }));\n  return <p {...b()} />;",
    );
    island(
        "const f = useCallback(() => 1, []);\n  useLayoutEffect(() => f(), []);\n  return <p />;",
        "const f = () => 1;\n  onMount(() => f());\n  return <p />;",
    );
    let own = "const location = \"a\";\n  return <p>{location}</p>;";
    island(own, own);
    island(
        "const router = useRouter();\n  return <p onClick={() => router.replace(\"/\")} />;",
        "return <p onClick={() => navigate(\"/\", { replace: true })} />;",
    );
}

#[test]
fn a_component_that_would_not_do_the_same_is_left() {
    let state = "const [a, setA] = useState(0);";
    left_island(&format!("{state}\n  if (a) {{\n    return null;\n  }}\n  return <p />;"), "it returns earlier");
    left_island(&format!("{state}\n  return <p>{{[1].map((a) => a)}}</p>;"), "has the name of a part of its state");
    left_island("useEffect(() => {});\n  return <p />;", "it uses something of React");
    let of_browser = "rt has none of the names of a browser";
    left_island(
        &format!("{state}\n  useEffect(() => {{ document.title = String(a); }}, [a]);\n  return <p />;"),
        of_browser,
    );
    left_island("return <p onClick={() => window.scrollTo(0, 0)} />;", of_browser);
    left_island("const [a] = useReducer(f, 0);\n  return <p>{a}</p>;", "it uses something of React");
    left_island("const a = useOwn();\n  return <p>{a}</p>;", "it calls a hook of the project");
    left_island(
        "const router = useRouter();\n  return <p onClick={() => router.refresh()} />;",
        "rt has `navigate` only",
    );
    left_island("const router = useRouter();\n  return <Own router={router} />;", "rt has `navigate` only");
    let page = "export default function Page() {\n  return <p />;\n}";
    let to = "src/routes/a/[id]/index.tsx";
    left("app/a/[id]/page.tsx", to, "\"use client\";\n", page, "a page of rt runs in the server");
}

#[test]
fn a_component_that_is_exported_apart_is_an_island_too() {
    let code = "const Box = ({ a }: Props) => <p>{a}</p>;\n\nexport default Box;";
    let (text, _) = made("lib/box.tsx", "src/lib/box.tsx", "\"use client\";\n", code);
    assert_eq!(
        text,
        "import { island } from \"rt:ui\";\nimport { save } from \"./actions\";\n\nconst Box = island(({ a }: Props) => <p>{a}</p>);\n\n\
         export default Box;\n"
    );
}

#[test]
fn a_name_that_the_file_has_already_is_not_taken() {
    let code = "const env = 1;\nexport const url = process.env.URL;";
    let made = project(&[("lib/url.ts", code)]);
    assert!(made.report.markdown().contains("the file has something with the name"), "{}", made.report.markdown());
}

#[test]
fn a_middleware_with_paths_of_its_own_is_left() {
    let code = "export default function own(request: NextRequest) {\n  return NextResponse.next();\n}\n\n\
                export const config = { matcher: \"/a\" };";
    left("middleware.ts", "src/middleware.ts", "", code, "rt has no `config` of a middleware");
    let code = "const own = () => NextResponse.next();\n\nexport default own;";
    let (text, _) = made("middleware.ts", "src/middleware.ts", "", code);
    let step = "const step = async (_: Ctx, next: () => Promise<Response>): Promise<Response> => next();\n\n\
                export default middleware(step);\n";
    assert!(text.ends_with(step), "{text}");
}

#[test]
fn a_file_without_code_goes_with_the_one_that_imports_it() {
    let page = "import \"./page.css\";\nimport \"@/styles/a.css\";\nimport \"../../out.css\";\n";
    let made = project(&[("app/a/page.tsx", page), ("broken.ts", "const = 1;")]);
    let expected = "import \"../../app/a/page.css\";\nimport \"../../styles/a.css\";\nimport \"../../out.css\";\n";
    assert_eq!(text(&made, "src/routes/a/index.tsx"), expected);
    let copies: Vec<(&str, &str)> = made.copies.iter().map(|(from, to)| (from.as_str(), to.as_str())).collect();
    let all =
        [("app/a/page.css", "src/app/a/page.css"), ("out.css", "src/out.css"), ("styles/a.css", "src/styles/a.css")];
    assert_eq!(copies, all);
    assert!(made.report.markdown().contains("it has a syntax error"));
}

#[test]
fn a_layout_keeps_its_slots() {
    let layout = |props: &str| {
        let code =
            format!("export default function Layout({props}) {{\n  return <main>{{children}}{{team}}</main>;\n}}");
        made("app/a/layout.tsx", "src/routes/a/_layout.tsx", "", &code)
    };
    let (text, report) = layout("{ team, children }: { children: React.ReactNode; team: React.ReactNode }");
    assert!(!report.contains("to finish"), "{report}");
    let own = "Layout({ children, team }: { children: JSX.Element; team: JSX.Element }): JSX.Element {";
    assert!(text.contains(own), "{text}");
    let (_, report) = layout("{ staff: team, children }: Props");
    assert!(report.contains("the props of a layout keep their names in rt"), "{report}");
}
