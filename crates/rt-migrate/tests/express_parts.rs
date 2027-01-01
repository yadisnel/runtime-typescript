//! What each construct of Express becomes, and why some are left.

use rt_migrate::{File, Migrated, express::migrate};

fn project(files: &[(&str, &str)]) -> Migrated {
    let file = |(path, text): &(&str, &str)| File { path: (*path).to_owned(), text: (*text).to_owned() };
    migrate(&files.iter().map(file).collect::<Vec<_>>())
}

/// A program with `code` after its application `app`.
fn app(code: &str) -> Migrated {
    project(&[("src/index.ts", &format!("import express from \"express\";\nconst app = express();\n{code}\n"))])
}

fn text<'m>(made: &'m Migrated, path: &str) -> &'m str {
    let paths: Vec<&str> = made.files.iter().map(|file| file.path.as_str()).collect();
    let file = made.files.iter().find(|file| file.path == path);
    &file.unwrap_or_else(|| panic!("no {path} in {paths:?}")).text
}

/// The body of the only handler of a program, without the line of its declaration.
#[track_caller]
fn handler(body: &str, expected: &str) {
    let made = app(&format!("app.post(\"/a/:id\", async (req, res, next) => {{\n  {body}\n}});"));
    assert_eq!(made.report.counts(), (1, 0), "{}", made.report.markdown());
    let whole = text(&made, "src/app.ts");
    let start = "export async function postAId(ctx: Ctx<{ id: string }>): Promise<Response> {\n  ";
    let own = whole.split_once(start).unwrap_or_else(|| panic!("{whole}")).1;
    assert_eq!(own, format!("{expected}\n}}\n"));
}

/// Why a handler with this body is left.
#[track_caller]
fn left(body: &str, why: &str) {
    let made = app(&format!("app.post(\"/a/:id\", async (req, res, next) => {{\n  {body}\n}});"));
    assert_eq!(made.report.counts(), (0, 1), "{}", text(&made, "src/app.ts"));
    let report = made.report.markdown();
    assert!(report.contains(&format!("- `app.post(\"/a/:id\")`: {why}\n")), "{report}");
    assert!(text(&made, "src/app.ts").contains(body));
}

#[test]
fn an_answer_is_what_the_function_returns() {
    handler("res.json({ a: 1 });", "return ctx.json({ a: 1 });");
    handler("res.status(201).json({ a: 1 });", "return ctx.json({ a: 1 }, { status: 201 });");
    handler("res.send(`<p>${1}</p>`);", "return ctx.html(`<p>${1}</p>`);");
    handler("res.status(400).send([1]);", "return ctx.json([1], { status: 400 });");
    handler("res.status(204).end();", "return ctx.status(204);");
    handler("res.send();", "return ctx.status(200);");
    handler("res.sendStatus(404);", "return ctx.status(404);");
    handler("res.redirect(301, \"/b\");", "return ctx.redirect(\"/b\", 301);");
    handler("res.redirect(\"/b\");\n  return;", "return ctx.redirect(\"/b\");");
    handler("return (res.json(1));", "return ctx.json(1);");
}

#[test]
fn what_goes_before_the_answer_is_of_the_context() {
    handler("res.set(\"a\", \"b\");\n  res.end();", "ctx.header(\"a\", \"b\");\n  return ctx.status(200);");
    handler("res.cookie(\"a\", \"b\");\n  res.end();", "ctx.cookies.set(\"a\", \"b\");\n  return ctx.status(200);");
}

#[test]
fn the_request_is_read_from_the_context() {
    handler(
        "res.json([req.params.id, req.method, req.ip, req.path, req.hostname]);",
        "return ctx.json([ctx.params.id, ctx.method, ctx.ip, ctx.url.pathname, ctx.url.hostname]);",
    );
    handler(
        "res.json([req.query.a, req.headers[\"b\"], req.cookies.c, req.header(\"d\")]);",
        "return ctx.json([(ctx.url.searchParams.get(\"a\") ?? undefined), (ctx.headers.get(\"b\") ?? undefined), \
         ctx.cookies.get(\"c\"), (ctx.headers.get(\"d\") ?? undefined)]);",
    );
    handler("res.json((req.body as A).b);", "return ctx.json(((await ctx.body<A>())).b);");
    handler("const a: A = req.body;\n  res.json(a);", "const a: A = await ctx.body<A>();\n  return ctx.json(a);");
    handler(
        "const { b }: A = req.body;\n  res.json(b);",
        "const { b }: A = await ctx.body<A>();\n  return ctx.json(b);",
    );
}

#[test]
fn every_path_ends_with_an_answer() {
    handler(
        "if (a) { res.json(1); } else { res.json(2); }",
        "if (a) { return ctx.json(1); } else { return ctx.json(2); }",
    );
    handler("if (a) { throw b; }\n  next(c);", "if (a) { throw b; }\n  throw c;");
    handler(
        "try { res.json(await a()); } catch (error) { next(error); }",
        "try { return ctx.json(await a()); } catch (error) { throw error; }",
    );
    handler(
        "switch (a) {\n    case 1:\n    case 2:\n      res.json(1);\n      break;\n    default:\n      res.json(2);\n  }",
        "switch (a) {\n    case 1:\n    case 2:\n      return ctx.json(1);\n    default:\n      return ctx.json(2);\n  }",
    );
    handler(
        "for (const a of req.params.id) { if (a) { return res.json(a); } }\n  res.end();",
        "for (const a of ctx.params.id) { if (a) { return ctx.json(a); } }\n  return ctx.status(200);",
    );
    handler(
        "for (let a = 0, b; a < 2; a += 1) { f(a); }\n  while (a) { a -= 1; }\n  do { a += 1; } while (b);\n  res.end();",
        "for (let a = 0, b; a < 2; a += 1) { f(a); }\n  while (a) { a -= 1; }\n  do { a += 1; } while (b);\n  \
         return ctx.status(200);",
    );
}

#[test]
fn a_handler_is_converted_whole_or_left() {
    let whole = "it uses the request or the response in a way that `Ctx` does not have";
    for body in [
        "res.write(\"a\");\n  res.end();",
        "f(req);\n  res.end();",
        "f({ res });\n  res.end();",
        "res.status(200).type(\"a\").send(\"b\");",
        "res.status(...a).end();",
        "res.json(...a);",
        "a().then((b) => res.json(b));",
        "res.end();\n  function f() { return req.url; }",
    ] {
        let made = app(&format!("app.get(\"/\", (req, res) => {{\n  {body}\n}});"));
        assert_eq!(made.report.counts(), (0, 1), "{body}: {}", made.report.markdown());
    }
    left("f(res);\n  res.end();", whole);
    left("res.json(1);\n  f();", "it does something after its answer");
    left("if (a) { res.json(1); }\n  f();", "it does something after its answer");
    left("try { res.end(); } finally { f(); }", "it does something after its answer");
    left("if (a) { return res.json(1); }", "one of its paths gives no answer");
    left("return;", "one of its paths gives no answer");
    left("switch (a) { case 1: res.end(); break; }", "one of its paths gives no answer");
    left("next();", "it goes on to the next handler");
    left("f(next);\n  res.end();", "it goes on to the next handler");
    left("res.json(req.body);", "the body needs a type, as in `req.body as NewUser`");
    left("const { a } = req.body;\n  res.json(a);", "the body needs a type, as in `req.body as NewUser`");
    left("f(() => req.body as A);\n  res.end();", "the body needs a type, as in `req.body as NewUser`");
    left("res.send(a);", "the type of what it sends is not written there");
    left("const ctx = 1;\n  res.json(ctx);", "it has something called `ctx`");
}

/// The reasons of the report for a program with `code`.
fn reasons(code: &str) -> Vec<String> {
    let report = app(code).report.markdown();
    let of = |line: &str| {
        line.strip_prefix("  - `app.").and_then(|line| line.split_once("`: ")).map(|(_, why)| why.to_owned())
    };
    report.lines().filter_map(of).collect()
}

#[test]
fn a_route_that_no_file_has_is_left() {
    let same = "app.get(\"/a\", (_q, s) => s.end());\n";
    let cases = [
        ("app.all(\"/\", (_q, s) => s.end());", "rt has no conversion for this method"),
        ("app.get(/a/, (_q, s) => s.end());", "its path is not a text"),
        ("app.get(\"/a(b)?\", (_q, s) => s.end());", "no file name has its path"),
        ("app.get(\"title\");", "it has no handler"),
        ("app.get();", "it has no path"),
        ("app.get(\"/b\", make());", "it is not a function of the project"),
        ("app.get(\"/b\", other);", "it is not a function of the project"),
        ("app.get(\"/b\", ({ a }, s) => s.end());", "its parameters are not those of a handler"),
        ("app.get(\"/a\", (_q, s) => s.json(1));", "another handler answers it before"),
        (
            "app.get(\"/:x/b\", (_q, s) => s.end());\napp.get(\"/:y\", (_q, s) => s.end());",
            "another route gives its parameter another name",
        ),
        ("function f(q, s) { s.end(); }\napp.get(\"/b\", f);\nf(1, 2);", "other code calls its function too"),
        (
            "function f(q, s) { s.end(); }\napp.get(\"/b\", f);\napp.get(\"/c/:d\", f);",
            "its function answers routes with other parameters",
        ),
    ];
    for (code, why) in cases {
        assert_eq!(reasons(&format!("{same}{code}")), [why], "{code}");
    }
}

#[test]
fn a_step_goes_to_the_folder_of_its_path() {
    let made = app("app.use(\"/a\", (req, res, next) => { next(); });\napp.get(\"/a\", (_q, s) => s.end());");
    assert_eq!(made.report.counts(), (2, 0));
    let expected = "import { middleware } from \"rt:http\";\nimport { beforeA } from \"../../app.ts\";\n\nexport default middleware(beforeA);\n";
    assert_eq!(text(&made, "src/routes/a/middleware.ts"), expected);
}

#[test]
fn a_step_that_no_middleware_is_stays() {
    let route = "app.get(\"/a\", (_q, s) => s.end());\n";
    let cases = [
        (format!("{route}app.use((q, s, n) => n());"), "a route goes before it"),
        ("app.use(express.json(), cors());".to_owned(), "it is not a function of the project"),
        ("app.use(express.static(\"public\"));".to_owned(), "rt serves the files of `public/`"),
        ("app.use((q, s) => s.sendStatus(404));".to_owned(), "it answers the paths without a route"),
        ("app.use(\"/a\", (e, q, s, n) => n(e));".to_owned(), "it answers the errors of some routes only"),
        ("app.use((e: A, q, s, n) => n(e));".to_owned(), "its error is not an `Error`"),
        (
            "app.use((q, s, n) => { f(q.params.a); n(); });".to_owned(),
            "a middleware of rt does not know the parameters of the routes",
        ),
        (
            "app.use((q, s, n) => { q.user = 1; n(); });".to_owned(),
            "it uses the request or the response in a way that `Ctx` does not have",
        ),
        ("app.use(\"/a?\", (q, s, n) => n());".to_owned(), "no folder has its path"),
        (
            "app.use(\"/a\", (q, s, n) => { f(q.path); n(); });".to_owned(),
            "`req.path` and `req.url` start after the path of its router, and `ctx.url` has the whole one",
        ),
    ];
    for (code, why) in cases {
        assert_eq!(reasons(&code), [why], "{code}");
    }
}

#[test]
fn a_package_is_what_rt_has_in_its_place() {
    let made = project(&[(
        "index.ts",
        "import express, { json } from \"express\";\nimport cors from \"cors\";\nimport morgan from \"morgan\";\n\
         const app = express();\napp.use(json());\napp.use(cors());\napp.use(cors({ maxAge: 3 }));\n\
         app.use(cors({ ...a }));\napp.use(morgan(\"dev\"));\n",
    )]);
    let report = made.report.markdown();
    assert_eq!(made.report.counts(), (2, 3), "{report}");
    assert!(report.contains("rt has no conversion for its package"));
    assert!(report.contains("`cors` of rt has other options"));
    assert_eq!(text(&made, "src/middleware.ts"), "import { cors } from \"rt:http\";\n\nexport default cors();\n");
    assert_eq!(text(&made, "src/main.ts"), "import \"./app.ts\";\n");
}

#[test]
fn a_package_with_options_that_rt_has_elsewhere_is_left() {
    let made = project(&[(
        "index.ts",
        "import express from \"express\";\nimport cookieParser from \"cookie-parser\";\nconst app = express();\n\
         app.use(express.urlencoded({ extended: true }));\napp.use(cookieParser());\n\
         app.use(express.json({ limit: \"10mb\" }));\napp.use(cookieParser(\"secret\"));\n",
    )]);
    let report = made.report.markdown();
    assert_eq!(made.report.counts(), (2, 2), "{report}");
    assert!(report.contains("`[limits] body` of `rt.toml` is the size of a body, and the other options are not in rt"));
    assert!(report.contains("rt does not sign the cookies of a request"), "{report}");
    assert!(text(&made, "src/app.ts").contains("app.use(express.json({ limit: \"10mb\" }));"));
}

#[test]
fn a_router_under_a_path_has_the_whole_one_in_rt() {
    let why = "`req.path` and `req.url` start after the path of its router";
    let of = |mounted: &str| {
        let made = app(&format!(
            "const own = express.Router();\nown.get(\"/a\", (req, res) => res.send(`<p>${{req.path}}</p>`));\n{mounted}"
        ));
        made.report.markdown()
    };
    assert!(!of("app.use(own);").contains(why), "{}", of("app.use(own);"));
    assert!(of("app.use(\"/b\", own);").contains(why), "{}", of("app.use(\"/b\", own);"));
    // The function that the first route converts is not that of the second one.
    let made = app(
        "const own = express.Router();\nfunction f(req, res) { res.send(`<p>${req.path}</p>`); }\napp.get(\"/a\", \
         f);\nown.get(\"/c\", f);\napp.use(\"/b\", own);",
    );
    assert!(made.report.markdown().contains(why), "{}", made.report.markdown());
    assert!(text(&made, "src/routes/a/index.ts").contains("f(ctx)"));
}

#[test]
fn what_a_program_does_when_it_listens_is_not_lost() {
    for own in ["() => console.log(\"ready\")", "() => {\n  console.log(\"a\");\n  console.info(\"b\");\n}", "() => {}"]
    {
        let made = app(&format!("const PORT = 3000;\napp.listen(PORT, {own});"));
        assert_eq!((made.port, made.report.counts()), (Some(3000), (1, 0)), "{}", made.report.markdown());
    }
    let code = "const PORT = 3000;\napp.listen(PORT, () => {\n  connect();\n});";
    assert_eq!(reasons(code), ["it runs code when it listens: put it in `src/main.ts`, which runs at the start"]);
    let made = app(code);
    assert_eq!(made.port, None);
    assert!(text(&made, "src/app.ts").contains(code), "{}", text(&made, "src/app.ts"));
    let why = "its address goes in `[server] hostname` of `rt.toml`";
    assert_eq!(reasons("app.listen(80, \"127.0.0.1\");"), [why]);
    assert_eq!(reasons("app.listen(80, \"::\", () => {});"), [why]);
}

#[test]
fn the_port_is_the_one_the_program_has() {
    let port = |code: &str| app(code).port;
    assert_eq!(port("app.listen(8080);"), Some(8080));
    assert_eq!(port("const PORT = Number(process.env.PORT ?? 3000);\napp.listen(PORT);"), Some(3000));
    assert_eq!(port("app.listen(PORT);"), None);
    assert_eq!(port("app.listen();"), None);
    assert_eq!(port("app.listen(f());"), None);
    let made = app("const PORT = 3000;\napp.listen(PORT);");
    assert_eq!(made.files, []);
}

#[test]
fn the_application_of_another_file_is_the_same() {
    let made = project(&[
        (
            "src/app.ts",
            "import express from \"express\";\nexport const app = express();\napp.get(\"/\", (_q, s) => s.end());\n",
        ),
        ("src/index.ts", "import { app } from \"./app\";\napp.listen(80);\n"),
        ("src/seed.ts", "export * from \"./app\";\nexport { app as other } from \"./app\";\n"),
    ]);
    assert_eq!((made.report.counts(), made.port), ((2, 0), Some(80)));
    assert!(!made.files.iter().any(|file| file.path == "src/index.ts"));
    assert_eq!(text(&made, "src/seed.ts"), "export * from \"./app.ts\";\nexport { app as other } from \"./app.ts\";\n");
}

#[test]
fn an_application_that_other_code_has_stays() {
    let made = project(&[
        ("src/app.ts", "import express from \"express\";\nconst app = express();\nexport default app;\n"),
        ("tests/app.test.ts", "import app from \"../src/app\";\nrequest(app);\n"),
    ]);
    assert!(text(&made, "src/app.ts").contains("const app = express();"));
}

#[test]
fn a_file_with_an_error_stays_and_a_router_without_application_too() {
    let made = project(&[
        ("src/a.ts", "const = ;\n"),
        ("src/b.ts", "import { Router } from \"express\";\nconst b = Router();\nb.get(\"/\", (_q, s) => s.end());\n"),
    ]);
    let report = made.report.markdown();
    assert!(report.contains("- `src/a.ts`: it has a syntax error\n"), "{report}");
    assert!(report.contains("- `b.get(\"/\")`: no application mounts its router\n"), "{report}");
    assert_eq!(text(&made, "src/a.ts"), "const = ;\n");
}

#[test]
fn two_routers_with_one_folder_do_not_share_a_step() {
    let router = |name: &str, code: &str| {
        format!("import {{ Router }} from \"express\";\nexport const {name} = Router();\n{code}\n")
    };
    let made = project(&[
        ("src/a.ts", &router("a", "a.use((q, s, n) => n());\na.use(a);")),
        (
            "src/b.ts",
            "import express from \"express\";\nimport * as c from \"./a\";\nimport { a } from \"./a\";\nconst b = express();\nb.use(a);\n",
        ),
    ]);
    let report = made.report.markdown();
    assert!(report.contains("its folder has the routes of other routers"), "{report}");
}
