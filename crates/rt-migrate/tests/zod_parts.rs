//! What each schema of Zod becomes, and why some are left.

use rt_migrate::{File, Migrated, express, next};

fn project(migrate: fn(&[File]) -> Migrated, files: &[(&str, &str)]) -> Migrated {
    let file = |(path, text): &(&str, &str)| File { path: (*path).to_owned(), text: (*text).to_owned() };
    migrate(&files.iter().map(file).collect::<Vec<_>>())
}

fn text<'m>(made: &'m Migrated, path: &str) -> &'m str {
    let paths: Vec<&str> = made.files.iter().map(|file| file.path.as_str()).collect();
    let file = made.files.iter().find(|file| file.path == path);
    &file.unwrap_or_else(|| panic!("no {path} in {paths:?}")).text
}

const ZOD: &str = "import { z } from \"zod\";\n\n";

/// A file with `code`, after its import of Zod.
fn made(code: &str) -> (String, String) {
    let made = project(express::migrate, &[("src/a.ts", &format!("{ZOD}{code}\n"))]);
    (text(&made, "src/a.ts").to_owned(), made.report.markdown())
}

/// The type of a schema.
#[track_caller]
fn ty(schema: &str, expected: &str) {
    let (text, report) = made(&format!("export const A = {schema};"));
    assert!(!report.contains("to finish"), "{schema}\n{report}");
    let own = text.split_once("export type A = ").unwrap_or_else(|| panic!("{schema}\n{text}")).1;
    assert_eq!(own, format!("{expected};\n"), "{schema}");
}

/// Why a schema is left.
#[track_caller]
fn left(schema: &str, why: &str) {
    let code = format!("export const A = {schema};");
    let (text, report) = made(&code);
    assert!(report.contains(&format!("- `A`: {why}")), "{schema}\n{report}\n{text}");
    assert_eq!(text, format!("{ZOD}{code}\n"));
}

/// What a program with a schema `UserSchema` and more `code` becomes, without its imports.
#[track_caller]
fn uses(code: &str, expected: &str) {
    let user = "const UserSchema = z.object({ name: z.string() });\ntype User = z.infer<typeof UserSchema>;\n\n";
    let (text, report) = made(&format!("{user}{code}"));
    assert!(!report.contains("to finish"), "{report}\n{text}");
    let own = text.split_once("interface User {\nname: string;\n}\n\n").unwrap_or_else(|| panic!("{text}")).1;
    assert_eq!(own, format!("{expected}\n"));
}

#[test]
fn a_value_has_its_type() {
    ty("z.string()", "string");
    ty("z.number()", "number");
    ty("z.boolean()", "boolean");
    ty("z.null()", "null");
    ty("z.unknown()", "unknown");
    ty("z.any()", "unknown");
    ty("z.literal(\"a\")", "\"a\"");
    ty("z.literal([1, -2])", "1 | -2");
    ty("z.enum([\"a\", \"b\"])", "\"a\" | \"b\"");
    ty("z.array(z.string())", "string[]");
    ty("z.array(z.enum([\"a\", \"b\"]))", "(\"a\" | \"b\")[]");
    ty("z.string().min(1).array().max(3)", "(string & MinLength<1>)[] & MaxLength<3>");
    ty("z.tuple([z.string(), z.number()])", "[string, number]");
    ty("z.nullable(z.string())", "string | null");
    ty("z.string().nullable()", "string | null");
    ty("z.union([z.string(), z.number()])", "string | number");
    ty("z.string().or(z.number()).or(z.null())", "string | number | null");
    ty("z.object({ a: z.string() }).nullable()", "{\na: string;\n} | null");
}

#[test]
fn a_limit_is_a_type_too() {
    ty("z.string().min(2).max(5)", "string & MinLength<2> & MaxLength<5>");
    ty("z.string().length(2)", "string & MinLength<2> & MaxLength<2>");
    ty("z.string().nonempty()", "string & MinLength<1>");
    ty("z.string().trim().min(1)", "string & Trim & MinLength<1>");
    ty("z.string().email().max(9)", "Email & MaxLength<9>");
    ty("z.email()", "Email");
    ty("z.uuid()", "Uuid");
    ty("z.string().uuid()", "Uuid");
    ty("z.iso.datetime({ offset: true })", "Iso8601");
    ty("z.string().datetime({ offset: true })", "Iso8601");
    ty("z.string().regex(/^[a-z]+\\/\\d$/)", "string & Pattern<\"^[a-z]+/\\\\d$\">");
    ty("z.number().min(0).max(1_000)", "number & Min<0> & Max<1000>");
    ty("z.number().gte(-1).lte(1)", "number & Min<-1> & Max<1>");
    ty("z.number().nonnegative().finite()", "number & Min<0>");
    ty("z.number().nonpositive()", "number & Max<0>");
    ty("z.number().positive().int()", "number & Integer & Min<1>");
    ty("z.number().int().gt(2).lt(9)", "number & Integer & Min<3> & Max<8>");
    ty("z.int().negative()", "number & Integer & Max<-1>");
}

#[test]
fn an_object_is_an_interface() {
    let code = "export const BookSchema = z.object({\n  // What it is called.\n  title: z.string(),\n  \"sub-title\": \
                z.string().optional(),\n  note: z.string().nullish(),\n  tags: z.array(z.string()),\n});";
    let (text, _) = made(code);
    assert_eq!(
        text,
        "export interface Book {\n// What it is called.\ntitle: string;\n\"sub-title\"?: string | undefined;\n\
         note?: string | null | undefined;\ntags: string[];\n}\n"
    );
    let code = "export const BookSchema = z.object({\n  title: z.string(), // What it is called.\n  // How long it \
                is.\n  pages: z.number(), /* No cover. */\n});";
    assert_eq!(
        made(code).0,
        "export interface Book {\n// What it is called.\ntitle: string;\n// How long it is.\n/* No cover. */\npages: \
         number;\n}\n"
    );
    let kinds = "const A = z.object({ kind: z.literal(\"a\"), n: z.number() });\nconst B = z.object({ kind: \
                 z.enum([\"b\", \"c\"]) });\nexport const Own = z.discriminatedUnion(\"kind\", [A, B]);";
    assert!(made(kinds).0.ends_with("export type Own = A | B;\n"), "{}", made(kinds).0);
}

#[test]
fn an_object_takes_the_fields_of_another_one() {
    let own = |more: &str| {
        let (text, report) =
            made(&format!("const A = z.object({{ a: z.string(), b: z.number() }});\nconst B = {more};"));
        assert!(!report.contains("to finish"), "{report}");
        text.split_once("interface B {\n").unwrap_or_else(|| panic!("{text}")).1.replace('\n', " ")
    };
    assert_eq!(own("A.extend({ b: z.string(), c: z.null() })"), "a: string; b: string; c: null; } ");
    assert_eq!(own("A.merge(z.object({ c: z.null() }))"), "a: string; b: number; c: null; } ");
    assert_eq!(own("A.partial()"), "a?: string | undefined; b?: number | undefined; } ");
    assert_eq!(own("A.pick({ a: true })"), "a: string; } ");
    assert_eq!(own("A.omit({ a: true })"), "b: number; } ");
}

#[test]
fn a_default_is_given_after_the_validation() {
    let code = "const PageSchema = z.object({ q: z.string().optional(), size: z.number().default(10), \
                by: z.string().nullable().default(\"id\") });\nexport function read(value: unknown) {\n  \
                const own = PageSchema.safeParse(value);\n  return own.success ? own.data : PageSchema.parse({});\n}";
    let (text, report) = made(code);
    assert!(!report.contains("to finish"), "{report}");
    assert_eq!(
        text,
        "import { tryValidate, validate } from \"rt:validate\";\n\ninterface Page {\nq?: string | undefined;\nsize: \
         number;\nby: string | null;\n}\n\ninterface PageInput {\nq?: string | undefined;\nsize?: number | \
         undefined;\nby?: string | null | undefined;\n}\n\nfunction completedPage(given: PageInput): Page {\n  \
         return { ...given, size: given.size ?? 10, by: given.by === undefined ? \"id\" : given.by };\n}\n\
         export function read(value: unknown) {\n  const own = \
         tryValidate<PageInput>(value).map(completedPage);\n  return own.ok ? own.value : \
         completedPage(validate<PageInput>({}));\n}\n"
    );
}

#[test]
fn a_use_of_a_schema_validates_with_its_type() {
    uses("export const a = UserSchema.parse(b);", "export const a = validate<User>(b);");
    uses("export const a = UserSchema.safeParse(b).success;", "export const a = is<User>(b);");
    uses("export const a = z.array(UserSchema).parse(b);", "export const a = validate<User[]>(b);");
    uses(
        "export function f(b: unknown) {\n  const a = UserSchema.safeParse(b);\n  if (!a.success) {\n    return \
         a.error.issues.map((own) => own.message);\n  }\n  return a.data.name;\n}",
        "export function f(b: unknown) {\n  const a = tryValidate<User>(b);\n  if (!a.ok) {\n    return \
         a.error.issues.map((own) => own.message);\n  }\n  return a.value.name;\n}",
    );
    uses("export type Users = z.output<typeof UserSchema>[];", "export type Users = User[];");
    uses("export type In = z.input<typeof UserSchema>;", "export type In = User;");
    uses(
        "export const f = (e: unknown) => e instanceof z.ZodError ? e.issues : [];",
        "export const f = (e: unknown) => e instanceof ValidationError ? e.issues : [];",
    );
    let interface = "export interface Admin extends z.infer<typeof UserSchema> {\n  level: number;\n}";
    uses(interface, "export interface Admin extends User {\n  level: number;\n}");
}

#[test]
fn a_schema_goes_with_all_the_files_that_use_it() {
    let files = [
        (
            "lib/schemas.ts",
            "import * as z from \"zod\";\nexport const userSchema = z.object({ name: z.string().min(1) });\n",
        ),
        ("lib/index.ts", "export { userSchema } from \"./schemas\";\n"),
        (
            "app/api/users/route.ts",
            "import { userSchema } from \"@/lib\";\nimport type { z } from \"zod\";\n\ntype User = z.infer<typeof \
             userSchema>;\n\nexport async function POST(request: Request) {\n  const body = await request.json();\n  \
             const user: User = userSchema.parse(body);\n  return Response.json(user);\n}\n",
        ),
        (
            "app/api/names/route.ts",
            "import { userSchema } from \"@/lib/schemas\";\n\nexport async function POST(request: Request) {\n  const \
             { name } = userSchema.parse(await request.json());\n  const own = userSchema.safeParse(await \
             request.json());\n  return Response.json([name, own.success]);\n}\n",
        ),
    ];
    let made = project(next::migrate, &files);
    assert!(!made.report.markdown().contains("to finish"), "{}", made.report.markdown());
    let schemas = "import type { MinLength } from \"rt:validate\";\nexport interface UserSchema {\nname: string & \
                   MinLength<1>;\n}\n";
    assert_eq!(text(&made, "src/lib/schemas.ts"), schemas);
    assert_eq!(text(&made, "src/lib/index.ts"), "export { type UserSchema } from \"./schemas.ts\";\n");
    let users = text(&made, "src/routes/api/users/index.ts");
    assert!(users.contains("type User = UserSchema;"), "{users}");
    assert!(users.contains("const body = await ctx.body<unknown>();"), "{users}");
    assert!(users.contains("const user: User = validate<UserSchema>(body);"), "{users}");
    let names = text(&made, "src/routes/api/names/index.ts");
    assert!(names.contains("const { name } = await ctx.body<UserSchema>();"), "{names}");
    assert!(names.contains("const own = tryValidate<UserSchema>(await ctx.body<unknown>());"), "{names}");
}

#[test]
fn an_import_of_types_has_only_the_types() {
    let schema = "import { z } from \"zod\";\nexport const pageSchema = z.object({ size: z.number().default(1) });\n";
    let user = "import type { z } from \"zod\";\nimport type { pageSchema } from \"./page\";\n\nexport type Page = \
                z.infer<typeof pageSchema>;\nexport type { pageSchema } from \"./page\";\n";
    let made = project(express::migrate, &[("src/page.ts", schema), ("src/user.ts", user)]);
    assert!(!made.report.markdown().contains("to finish"), "{}", made.report.markdown());
    let own = text(&made, "src/user.ts");
    assert!(own.contains("import type { PageSchema, PageSchemaInput } from \"./page"), "{own}");
    assert!(own.contains("export type Page = PageSchema;"), "{own}");
    assert!(own.contains("export type { PageSchema, PageSchemaInput } from \"./page"), "{own}");
}

#[test]
fn the_body_of_express_is_validated_by_its_context() {
    let code = "import express from \"express\";\nimport { z } from \"zod\";\nconst app = express();\nconst New = \
                z.object({ name: z.string() });\napp.post(\"/a\", (req, res) => {\n  const own = \
                New.parse(req.body);\n  res.json(own);\n});\napp.post(\"/b\", (req, res) => {\n  const own = \
                New.safeParse(req.body);\n  res.json(own.success);\n});\n";
    let made = project(express::migrate, &[("src/index.ts", code)]);
    assert!(!made.report.markdown().contains("to finish"), "{}", made.report.markdown());
    let text = text(&made, "src/app.ts");
    assert!(text.contains("const own = (await ctx.body<New>());"), "{text}");
    assert!(text.contains("const own = tryValidate<New>(await ctx.body<unknown>());"), "{text}");
}

#[test]
fn what_rt_does_not_validate_alike_is_left() {
    for own in ["z.string().refine((a) => a > \"b\")", "z.string().transform(Number)", "z.coerce.number()"] {
        left(own, "it runs code of the program");
    }
    left("z.string().toLowerCase()", "it runs code of the program");
    for own in ["z.date()", "z.record(z.string(), z.number())", "z.number().multipleOf(5)", "z.strictObject({})"] {
        left(own, "`rt:validate` has no type");
    }
    for own in ["z.string().url()", "z.url()", "z.iso.date()", "z.string().datetime()", "z.string().startsWith(\"a\")"]
    {
        left(own, "`rt:validate` has not that format");
    }
    left("z.string().min(LIMIT)", "a limit or a value of it is not written there");
    left("z.object({ a: z.number().default(LIMIT) })", "a limit or a value of it is not written there");
    left("z.object({ ...others })", "a limit or a value of it is not written there");
    left("z.number().positive()", "a limit without its own number");
    left("z.string().regex(/a/i)", "a pattern of rt has the flag `u`");
    left("z.string().regex(/\\-/)", "a pattern of rt has the flag `u`");
    left("z.string().min(1).trim()", "rt takes out the white space");
    left("z.union([z.object({ a: z.string() }), z.object({ b: z.string() })])", "no field tells the objects");
    left("z.object({ a: z.object({ b: z.number().default(1) }) })", "a default inside another schema");
    let of_field = "only a field of an object may be missing or have a default";
    for own in ["z.string().optional()", "z.number().default(1)", "z.array(z.string().optional())"] {
        left(own, of_field);
    }
    left("z.string().optional().array()", of_field);
    left("z.tuple([z.string(), z.number().optional()])", of_field);
}

#[test]
fn a_schema_that_is_left_keeps_all_that_goes_with_it() {
    let own = "const A = z.object({ a: z.string() });\nconst B = z.object({ a: A });\nconst C = z.string();\n";
    let code = format!("{own}export const a = [A.shape, C.parse(\"\")];\nexport const b = B.parse({{}});");
    let (text, report) = made(&code);
    assert_eq!(text, format!("{ZOD}{code}\n"));
    assert!(report.contains("- `A`: the program does something else with it"), "{report}");
    for name in ["B", "C"] {
        assert!(report.contains(&format!("- `{name}`: it goes with another part that is left")), "{report}");
    }
    let schema = "const A = z.object({ a: z.string() });\n";
    let of_result = "of what `safeParse` gives";
    let of_error = "of a `ZodError`";
    for (code, why) in [
        ("export const { data } = A.safeParse(1);", of_result),
        (
            "const own = A.safeParse(1);\nexport function f() {\n  const own = A.safeParse(1);\n  return own.error;\n}",
            of_result,
        ),
        ("export function f() {\n  const own = A.safeParse(1);\n  return own.error?.flatten();\n}", of_result),
        ("export const f = (e: unknown) => e instanceof z.ZodError && e.flatten();", of_error),
        ("export const f = A.parse(1, { error: String });", "`validate` of rt has no options"),
        ("export function f() {\n  return z.toJSONSchema(A);\n}", "it uses something of Zod"),
        ("export type F = z.ZodType<string>;", "it uses something of Zod"),
        ("export const f = z.string().optional().parse(1);", "only a field of an object may be missing"),
    ] {
        let (text, report) = made(&format!("{schema}{code}"));
        assert!(report.contains(why), "{code}\n{report}\n{text}");
        assert!(text.contains(code), "{text}");
    }
    let (_, report) = made("import { is } from \"./b\";\nexport const A = z.string();\nis(A);");
    assert!(report.contains("- `A`: the program does something else"), "{report}");
    let (_, report) = made("export const is = 1;\nexport const A = z.string();");
    assert!(report.contains("- `A`: the file has something with the name"), "{report}");
}

#[test]
fn the_report_says_what_is_not_the_same() {
    let (_, report) = made("export const A = z.string({ error: \"a\" }).min(2, \"b\");\nexport const B = z.email();");
    let own = "- `A`, as the type `A`: its own messages are not in the type; its lengths count graphemes\n";
    assert!(report.contains(own), "{report}");
    assert!(report.contains("- `B`, as the type `B`: `Email` is the format of"), "{report}");
}
