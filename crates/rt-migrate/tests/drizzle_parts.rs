//! What the tables and the queries of Drizzle become, and why some are left.

use rt_migrate::{File, Migrated, express};

const SCHEMA: &str = "import { boolean, index, integer, numeric, pgEnum, pgTable, serial, text, timestamp, uuid } from \
                      \"drizzle-orm/pg-core\";\nimport { sql } from \"drizzle-orm\";\n\n\
                      export const state = pgEnum(\"state\", [\"new\", \"it's old\"]);\n\n\
                      export const authors = pgTable(\"authors\", {\n  id: serial(\"id\").primaryKey(),\n  name: \
                      text(\"name\").notNull().unique(),\n});\n\n\
                      export const books = pgTable(\"books\", {\n  id: uuid(\"id\").primaryKey().defaultRandom(),\n  \
                      title: text(\"title\").notNull(),\n  authorId: integer(\"author_id\").notNull()\
                      .references(() => authors.id, { onDelete: \"cascade\" }),\n  price: numeric(\"price\", { \
                      precision: 8, scale: 2 }),\n  isLent: boolean(\"is_lent\").notNull().default(false),\n  state: \
                      state(\"state\").notNull().default(\"new\"),\n  createdAt: \
                      timestamp(\"created_at\").notNull().default(sql`now()`),\n}, (t) => [\n  \
                      index(\"books_title\").on(t.title),\n]);\n\nexport type Book = typeof books.$inferSelect;\n";
const CLIENT: &str = "import { drizzle } from \"drizzle-orm/node-postgres\";\nimport { Pool } from \"pg\";\n\n\
                      const pool = new Pool({ connectionString: process.env.DATABASE_URL });\n\
                      export const db = drizzle(pool);\n";
const IMPORTS: &str = "import { and, asc, desc, eq, gt, ilike, inArray, isNull, not, or } from \"drizzle-orm\";\n\
                       import { db } from \"./db\";\nimport { authors, books } from \"./schema\";\n\n";

fn project(files: &[(&str, &str)]) -> Migrated {
    let file = |(path, text): &(&str, &str)| File { path: (*path).to_owned(), text: (*text).to_owned() };
    express::migrate(&files.iter().map(file).collect::<Vec<_>>())
}

fn text<'m>(made: &'m Migrated, path: &str) -> &'m str {
    let paths: Vec<&str> = made.files.iter().map(|file| file.path.as_str()).collect();
    let file = made.files.iter().find(|file| file.path == path);
    &file.unwrap_or_else(|| panic!("no {path} in {paths:?}")).text
}

/// A project with `code` in `src/a.ts`.
fn made(code: &str) -> Migrated {
    let code = format!("{IMPORTS}{code}\n");
    project(&[("src/schema.ts", SCHEMA), ("src/db.ts", CLIENT), ("src/a.ts", &code)])
}

/// The template that a query becomes, after `await db`.
#[track_caller]
fn query(code: &str, expected: &str) {
    let given = "id: string, names: string[], n: number, on: Date";
    let made = made(&format!("export async function f({given}) {{\n  const own = await db.{code};\n  return own;\n}}"));
    let own = text(&made, "src/a.ts");
    assert!(!made.report.markdown().contains("to finish"), "{code}\n{}", made.report.markdown());
    let own = own.split_once("const own = await db.").unwrap_or_else(|| panic!("{own}")).1;
    let own = own.split_once(";\n  return own;").unwrap_or_else(|| panic!("{own}")).0;
    assert_eq!(own, expected, "{code}");
}

/// Why a query is left.
#[track_caller]
fn left(code: &str, why: &str) {
    let code = format!("export async function f(a?: string) {{\n  {code}\n}}");
    let made = made(&code);
    let report = made.report.markdown();
    assert!(report.contains(why), "{code}\n{report}");
    assert!(text(&made, "src/a.ts").contains(&code), "{}", text(&made, "src/a.ts"));
    // The client stays for it, and the tables too.
    assert!(text(&made, "src/db.ts").contains("export const db = drizzle(pool);"));
    assert!(text(&made, "src/schema.ts").contains("export const books = pgTable("));
}

const WHOLE: &str = "\"id\", \"title\", \"author_id\" as \"authorId\", \"price\"::text as \"price\", \
                     \"is_lent\" as \"isLent\", \"state\", \"created_at\" at time zone 'UTC' as \"createdAt\"";

#[test]
fn the_tables_are_a_migration_and_types() {
    let made = made("export const f = () => db.transaction(async (tx) => {\n  await tx.delete(books);\n});");
    assert!(!made.report.markdown().contains("to finish"), "{}", made.report.markdown());
    assert_eq!(
        text(&made, "migrations/0001_schema.sql"),
        "create type \"state\" as enum ('new', 'it''s old');\n\ncreate table \"authors\" (\n  \"id\" serial not null,\n  \"name\" \
         text not null,\n  primary key (\"id\"),\n  constraint \"authors_name_unique\" unique (\"name\")\n);\n\n\
         create table \"books\" (\n  \"id\" uuid not null default gen_random_uuid(),\n  \"title\" text not null,\n  \
         \"author_id\" integer not null,\n  \"price\" numeric(8, 2),\n  \"is_lent\" boolean not null default false,\n  \
         \"state\" \"state\" not null default 'new',\n  \"created_at\" timestamp not null default now(),\n  primary key \
         (\"id\"),\n  constraint \"books_author_id_authors_id_fk\" foreign key (\"author_id\") references \"authors\" \
         (\"id\") on delete cascade\n);\ncreate index \"books_title\" on \"books\" (\"title\");\n"
    );
    let schema = text(&made, "src/schema.ts");
    assert!(!schema.contains("drizzle") && !schema.contains("pgTable"), "{schema}");
    assert!(schema.contains("export interface Author {\n  id: number;\n  name: string;\n}"), "{schema}");
    assert!(
        schema.contains("  price: string | null;\n  isLent: boolean;\n  state: \"new\" | \"it's old\";\n"),
        "{schema}"
    );
    assert_eq!(schema.matches("Book").count(), 1, "{schema}");
    let client = text(&made, "src/db.ts");
    assert!(
        client.contains("export const db = postgres.connect(env.require(\"DATABASE_URL\"));\nuseDatabase(db);"),
        "{client}"
    );
    assert!(!client.contains("pool") && !client.contains("drizzle"), "{client}");
    let code = text(&made, "src/a.ts");
    assert!(code.contains("db.transaction(async (tx) => {\n  await tx.sql`delete from \"books\"`;\n})"), "{code}");
}

#[test]
fn a_select_is_a_template() {
    query("select().from(books)", &format!("sql<Book>`select {WHOLE} from \"books\"`"));
    query(
        "select({ id: books.id, name: books.title }).from(books)",
        "sql<{ id: string; name: string }>`select \"id\", \"title\" as \"name\" from \"books\"`",
    );
    let of = |on: &str, sql: &str| {
        let code = format!("select({{ id: books.id }}).from(books){on}");
        query(&code, &format!("sql<{{ id: string }}>`select \"id\" from \"books\"{sql}`"));
    };
    of(".where(eq(books.id, id))", " where \"id\" = ${id}");
    of(".where(gt(books.createdAt, on))", " where \"created_at\" > (${on}::timestamptz at time zone 'UTC')");
    of(
        ".where(and(ilike(books.title, `%${id}%`), or(isNull(books.price), eq(books.isLent, true))))",
        " where (\"title\" ilike ${`%${id}%`} and (\"price\" is null or \"is_lent\" = ${true}))",
    );
    of(".where(not(inArray(books.title, names)))", " where not (\"title\" in ${sql.in(names)})");
    of(
        ".orderBy(desc(books.createdAt), asc(books.title)).limit(10).offset(n)",
        " order by \"created_at\" desc, \"title\" limit 10 offset ${n}",
    );
    query(
        "select({ id: books.id, author: authors.name }).from(books).innerJoin(authors, eq(books.authorId, authors.id))",
        "sql<{ id: string; author: string }>`select \"books\".\"id\", \"authors\".\"name\" as \"author\" from \"books\" \
         join \"authors\" on \"books\".\"author_id\" = \"authors\".\"id\"`",
    );
    query(
        "query.authors.findFirst({ where: eq(authors.id, n) })",
        "sql<Author>`select \"id\", \"name\" from \"authors\" where \"id\" = ${n} limit 1`.maybeOne()",
    );
}

#[test]
fn a_change_is_a_template() {
    query(
        "insert(authors).values({ name: id }).returning()",
        "sql<Author>`insert into \"authors\" (\"name\") values (${id}) returning \"id\", \"name\"`",
    );
    query(
        "update(books).set({ price: null }).where(eq(books.id, id)).returning({ id: books.id })",
        "sql<{ id: string }>`update \"books\" set \"price\" = ${null}::text::numeric where \"id\" = ${id} returning \"id\"`",
    );
    query(
        "delete(books).where(eq(books.id, id)).returning({ id: books.id })",
        "sql<{ id: string }>`delete from \"books\" where \"id\" = ${id} returning \"id\"`",
    );
    let made = made(
        "interface New { title: string; authorId: number }\nexport async function f(own: New) {\n  await db.insert(books).values(own);\n}",
    );
    let code = text(&made, "src/a.ts");
    assert!(
        code.contains(
            "await db.sql`insert into \"books\" (\"title\", \"author_id\") values (${own.title}, ${own.authorId})`;"
        ),
        "{code}"
    );
}

#[test]
fn a_property_that_is_a_name_is_a_value_too() {
    let made = made(
        "export async function f(name: string, id: number) {\n  await db.insert(authors).values({ name });\n  \
         await db.update(authors).set({ name }).where(eq(authors.id, id));\n}",
    );
    let code = text(&made, "src/a.ts");
    assert!(code.contains("db.sql`insert into \"authors\" (\"name\") values (${name})`"), "{code}");
    assert!(code.contains("db.sql`update \"authors\" set \"name\" = ${name} where \"id\" = ${id}`"), "{code}");
}

#[test]
fn a_file_with_another_thing_of_that_name_is_left() {
    let code = "export interface Book {\n  pages: number;\n}\nexport async function f(own: Book) {\n  \
                return [own, await db.select().from(books)];\n}";
    let made = made(code);
    assert!(made.report.markdown().contains("something with the name"), "{}", made.report.markdown());
    assert!(text(&made, "src/a.ts").contains("await db.select().from(books)"));
}

/// `src/db.ts` of a project whose connection has a name that its address says too, with `rest` after the client.
fn with_connection(rest: &str) -> String {
    let client = "import { createClient } from \"@libsql/client\";\nimport { drizzle } from \"drizzle-orm/libsql\";\n\n\
                  const file = createClient({ url: \"file:library.db\" });\nexport const db = drizzle(file);\n";
    let schema = "import { sqliteTable, text } from \"drizzle-orm/sqlite-core\";\n\n\
                  export const authors = sqliteTable(\"authors\", { id: text(\"id\").primaryKey() });\n";
    let code = "import { db } from \"./db\";\nimport { authors } from \"./schema\";\n\n\
                export async function f() {\n  await db.delete(authors);\n}\n";
    let made = project(&[("src/schema.ts", schema), ("src/db.ts", &format!("{client}{rest}")), ("src/a.ts", code)]);
    text(&made, "src/db.ts").to_owned()
}

#[test]
fn a_connection_goes_with_its_client_when_a_text_has_its_name() {
    let own = with_connection("");
    assert!(own.contains("sqlite.open(\"library.db\")") && !own.contains("createClient"), "{own}");
}

#[test]
fn a_connection_that_something_else_uses_is_left() {
    let own = with_connection("export const close = () => file.close();\n");
    assert!(own.contains("sqlite.open(\"library.db\")") && own.contains("const file = createClient("), "{own}");
}

#[test]
fn what_an_async_function_returns_is_awaited() {
    let made = made(
        "export async function f() {\n  return db.select({ id: books.id }).from(books);\n}\nexport const g = async () => db.select({ id: books.id }).from(books);",
    );
    let code = text(&made, "src/a.ts");
    assert_eq!(code.matches("await db.sql<{ id: string }>`select \"id\" from \"books\"`").count(), 2, "{code}");
}

#[test]
fn a_query_without_the_same_sql_is_left() {
    left("await db.update(authors).set({ name: a }).where(eq(authors.id, 1));", "a value may be `undefined`");
    left(
        "await db.insert(books).values({ title: \"a\", authorId: 1, isLent: a === \"a\" ? true : undefined });",
        "a value may be `undefined`",
    );
    left("return db.select().from(books).leftJoin(authors, eq(books.authorId, authors.id));", "no single text in SQL");
    left("const where = eq(authors.id, 1);\n  await db.delete(authors).where(where);", "it uses something of Drizzle");
    left("const own = await db.delete(authors);\n  return own.rowCount;", "without `returning`");
    left("const own = db.select().from(authors);\n  return await own;", "a query is not awaited");
    left("return String(books);", "gives a table or the database");
}

#[test]
fn a_statement_that_is_left_does_not_keep_the_others() {
    let made = made(
        "export async function f() {\n  await db.delete(books);\n}\nexport async function g() {\n  return db.$count(books);\n}",
    );
    let code = text(&made, "src/a.ts");
    assert!(code.contains("await database.sql`delete from \"books\"`;"), "{code}");
    assert!(code.contains("return db.$count(books);"), "{code}");
    let client = text(&made, "src/db.ts");
    assert!(client.contains("export const db = drizzle(pool);\nexport const database = postgres.connect("), "{client}");
}

#[test]
fn a_schema_that_sql_does_not_have_is_left_whole() {
    let schema = "import { customType, pgTable, serial, text } from \"drizzle-orm/pg-core\";\nconst own = customType({ \
                  dataType: () => \"own\" });\nexport const a = pgTable(\"a\", { id: serial(\"id\").primaryKey(), b: own(\"b\") });\n\
                  export const c = pgTable(\"c\", { d: text(\"d\") });\n";
    let made = project(&[("src/schema.ts", schema), ("src/db.ts", CLIENT)]);
    assert_eq!(text(&made, "src/schema.ts"), schema);
    assert_eq!(text(&made, "src/db.ts"), CLIENT);
    assert!(made.files.iter().all(|file| !file.path.starts_with("migrations/")));
    let report = made.report.markdown();
    assert!(report.contains("- `a`: a column has a type or a default"), "{report}");
    assert!(report.contains("- `c`: the schema is converted whole"), "{report}");
}
