//! What the schema and the queries of Prisma become, and why some are left.

use rt_migrate::{File, Migrated, express};

const SCHEMA: &str = r#"generator client {
  provider = "prisma-client-js"
}

datasource db {
  provider = "postgresql"
  url      = env("DATABASE_URL")
}

enum State {
  NEW
  OLD
}

model Author {
  id    Int    @id @default(autoincrement())
  name  String @unique // what readers see
  books Book[]
}

model Book {
  id        String   @id @default(uuid())
  title     String   @db.VarChar(200)
  authorId  Int      @map("author_id")
  author    Author   @relation(fields: [authorId], references: [id], onDelete: Cascade)
  pages     Int?
  isLent    Boolean  @default(false)
  state     State    @default(NEW)
  createdAt DateTime @default(now())
  updatedAt DateTime @updatedAt

  @@unique([authorId, title])
  @@index([title])
  @@map("books")
}

model Note {
  id   Int  @id
  data Json
}

model Code {
  id   String @id @default(cuid())
  text String
}
"#;
const CLIENT: &str = "import { PrismaClient } from \"@prisma/client\";\n\n\
                      const globalForPrisma = globalThis as unknown as { prisma?: PrismaClient };\n\n\
                      export const prisma = globalForPrisma.prisma ?? new PrismaClient({ log: [\"error\"] });\n\n\
                      if (process.env.NODE_ENV !== \"production\") globalForPrisma.prisma = prisma;\n";
const IMPORTS: &str =
    "import { type Book, Prisma, State } from \"@prisma/client\";\nimport { prisma } from \"./db\";\n\n";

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
    project(&[("prisma/schema.prisma", SCHEMA), ("src/db.ts", CLIENT), ("src/a.ts", &code)])
}

/// What `await prisma.code` becomes.
#[track_caller]
fn query(code: &str, expected: &str) {
    let given = "id: string, names: string[], n: number";
    let made =
        made(&format!("export async function f({given}) {{\n  const own = await prisma.{code};\n  return own;\n}}"));
    let own = text(&made, "src/a.ts");
    assert!(!made.report.markdown().contains("to finish"), "{code}\n{}", made.report.markdown());
    let own = own.split_once("const own = ").unwrap_or_else(|| panic!("{own}")).1;
    let own = own.split_once(";\n  return own;").unwrap_or_else(|| panic!("{own}")).0;
    assert_eq!(own, expected, "{code}");
}

/// Why a query is left.
#[track_caller]
fn left(code: &str, why: &str) {
    let code = format!("export async function f(id: string, a?: string) {{\n  {code}\n}}");
    let made = made(&code);
    let report = made.report.markdown();
    assert!(report.contains(why), "{code}\n{report}");
    assert!(text(&made, "src/a.ts").contains(&code), "{}", text(&made, "src/a.ts"));
    // The client stays for it, beside the database of rt.
    let client = text(&made, "src/db.ts");
    assert!(client.contains("new PrismaClient(") && client.contains("export const database = "), "{client}");
}

const WHOLE: &str = "\"id\", \"title\", \"author_id\" as \"authorId\", \"pages\", \"isLent\", \"state\", \"createdAt\" at \
                     time zone 'UTC' as \"createdAt\", \"updatedAt\" at time zone 'UTC' as \"updatedAt\"";
const NOW: &str = "(${new Date()}::timestamptz at time zone 'UTC')";

#[test]
fn the_schema_is_a_migration() {
    let made = made("export const own = 1;");
    let migration = text(&made, "migrations/0001_schema.sql");
    assert_eq!(
        migration,
        r#"create type "State" as enum ('NEW', 'OLD');

create table "Author" (
  "id" serial not null,
  "name" text not null,
  constraint "Author_pkey" primary key ("id")
);
create unique index "Author_name_key" on "Author" ("name");

create table "Note" (
  "id" integer not null,
  "data" jsonb not null,
  constraint "Note_pkey" primary key ("id")
);

create table "Code" (
  "id" text not null,
  "text" text not null,
  constraint "Code_pkey" primary key ("id")
);

create table "books" (
  "id" text not null,
  "title" varchar(200) not null,
  "author_id" integer not null,
  "pages" integer,
  "isLent" boolean not null default false,
  "state" "State" not null default 'NEW',
  "createdAt" timestamp(3) not null default current_timestamp,
  "updatedAt" timestamp(3) not null,
  constraint "books_pkey" primary key ("id"),
  constraint "books_author_id_fkey" foreign key ("author_id") references "Author" ("id") on delete cascade on update cascade
);
create unique index "books_author_id_title_key" on "books" ("author_id", "title");
create index "books_title_idx" on "books" ("title");
"#
    );
    let client = text(&made, "src/db.ts");
    assert_eq!(
        client,
        "import { env } from \"rt:config\";\nimport { postgres } from \"rt:postgres\";\nimport { useDatabase } from \
         \"rt:sql\";\n\nexport const prisma = \
         postgres.connect(env.require(\"DATABASE_URL\"));\nuseDatabase(prisma);\n"
    );
    assert!(!made.files.iter().any(|file| file.path.ends_with(".prisma")));
}

#[test]
fn a_search_is_a_select() {
    query("book.findMany()", &format!("await prisma.sql<Book>`select {WHOLE} from \"books\"`"));
    query(
        "book.findMany({ where: { title: { contains: id }, pages: { gte: n, not: null } }, orderBy: [{ pages: \
         \"desc\" }, { title: \"asc\" }], take: 20, skip: n, select: { id: true, title: true, pages: false } })",
        "await prisma.sql<{ id: string; title: string }>`select \"id\", \"title\" from \"books\" where \"title\" like \
         ${`%${id}%`} and \"pages\" >= ${n} and \"pages\" is not null order by \"pages\" desc, \"title\" limit 20 \
         offset ${n}`",
    );
    query(
        "book.findUnique({ where: { id } })",
        &format!("(await prisma.sql<Book>`select {WHOLE} from \"books\" where \"id\" = ${{id}}`.maybeOne()) ?? null"),
    );
    query(
        "author.findFirst({ where: { name: id }, orderBy: { id: \"desc\" } })",
        "(await prisma.sql<Author>`select \"id\", \"name\" from \"Author\" where \"name\" = ${id} order by \"id\" desc \
         limit 1`.maybeOne()) ?? null",
    );
    query(
        "book.count({ where: { state: State.NEW, isLent: false } })",
        "(await prisma.sql<{ count: number }>`select count(*) as \"count\" from \"books\" where \"state\" = ${\"NEW\"} \
         and \"isLent\" = ${false}`.one()).count",
    );
}

#[test]
fn a_condition_has_groups_and_keys() {
    let ids = "select: { id: true }";
    let of = |on: &str| format!("await prisma.sql<{{ id: string }}>`select \"id\" from \"books\" where {on}`");
    query(
        &format!(
            "book.findMany({{ where: {{ OR: [{{ id }}, {{ pages: null, title: id }}], NOT: {{ pages: n }} }}, {ids} }})"
        ),
        &of("(\"id\" = ${id} or \"pages\" is null and \"title\" = ${id}) and not (\"pages\" = ${n})"),
    );
    query(&format!("book.findMany({{ where: {{ id: {{ in: names }} }}, {ids} }})"), &of("\"id\" in ${sql.in(names)}"));
    query(
        &format!("book.findUnique({{ where: {{ authorId_title: {{ authorId: n, title: id }} }}, {ids} }})"),
        &format!("({}.maybeOne()) ?? null", of("\"author_id\" = ${n} and \"title\" = ${id}")),
    );
}

#[test]
fn a_change_gives_what_the_client_gives() {
    query(
        "author.create({ data: { name: id } })",
        "await prisma.sql<Author>`insert into \"Author\" (\"name\") values (${id}) returning \"id\", \"name\"`.one()",
    );
    query(
        "book.create({ data: { title: id, authorId: n }, select: { id: true } })",
        &format!(
            "await prisma.sql<{{ id: string }}>`insert into \"books\" (\"id\", \"title\", \"author_id\", \"createdAt\", \
             \"updatedAt\") values (${{crypto.randomUUID()}}, ${{id}}, ${{n}}, {NOW}, {NOW}) returning \"id\"`.one()"
        ),
    );
    query(
        "book.update({ where: { id }, data: { pages: { increment: 1 } }, select: { pages: true } })",
        &format!(
            "await prisma.sql<{{ pages: number | null }}>`update \"books\" set \"pages\" = \"pages\" + ${{1}}, \
             \"updatedAt\" = {NOW} where \"id\" = ${{id}} returning \"pages\"`.one()"
        ),
    );
    query(
        "book.deleteMany({ where: { pages: { lt: n } } })",
        "{ count: Number((await prisma.sql`delete from \"books\" where \"pages\" < ${n}`.exec()).rowsAffected) }",
    );
    query(
        "author.createMany({ data: [{ name: id }, { name: \"b\" }] })",
        "{ count: Number((await prisma.sql`insert into \"Author\" (\"name\") values (${id}), \
         (${\"b\"})`.exec()).rowsAffected) }",
    );
}

#[test]
fn a_change_that_nobody_reads_still_fails_without_its_row() {
    let made =
        made("export async function f(id: string): Promise<void> {\n  await prisma.book.delete({ where: { id } });\n}");
    let code = text(&made, "src/a.ts");
    let expected =
        "await prisma.sql<{ id: string }>`delete from \"books\" where \"id\" = ${id} returning \"id\"`.one();";
    assert!(code.contains(expected), "{code}");
}

#[test]
fn a_transaction_has_its_queries() {
    let made = made(
        "export async function f(id: string): Promise<Book | null> {\n  return await prisma.$transaction(async (tx) => \
         {\n    await tx.author.deleteMany();\n    return tx.book.findUnique({ where: { id } });\n  });\n}",
    );
    let code = text(&made, "src/a.ts");
    assert!(code.contains("await prisma.transaction(async (tx) => {"), "{code}");
    assert!(code.contains("await tx.sql`delete from \"Author\"`;"), "{code}");
    assert!(code.contains("return (await tx.sql<Book>`select "), "{code}");
    assert!(code.contains("import type { Book } from \"./db.ts\""), "{code}");
    let client = text(&made, "src/db.ts");
    assert!(
        client.contains("export interface Book {\n  id: string;\n  title: string;\n  authorId: number;"),
        "{client}"
    );
    assert!(client.contains("state: \"NEW\" | \"OLD\";"), "{client}");
}

#[test]
fn an_enum_is_its_texts() {
    let made = made("export function next(own: State): State {\n  return own === State.NEW ? State.OLD : own;\n}");
    let code = text(&made, "src/a.ts");
    assert!(code.contains("return own === \"NEW\" ? \"OLD\" : own;"), "{code}");
    assert!(code.contains("import type { State }") || code.contains("import { type State }"), "{code}");
    assert!(text(&made, "src/db.ts").contains("export type State = \"NEW\" | \"OLD\";"));
}

#[test]
fn a_query_without_the_same_sql_is_left() {
    let missing = "`null` or `undefined`";
    left("return await prisma.book.findMany({ where: { title: a } });", missing);
    left(
        "await prisma.author.update({ where: { id: 1 }, data: { name: a } });",
        "`undefined`, which Prisma leaves out",
    );
    left("return await prisma.book.findMany({ include: { author: true } });", "rows of a relation");
    left("return await prisma.book.findMany({ where: { author: { name: id } } });", "rows of a relation");
    left("return await prisma.book.findMany({ take: -5 });", "no single text in SQL");
    left("return await prisma.book.findUniqueOrThrow({ where: { id } });", "no single text in SQL");
    left("return await prisma.note.findMany();", "type that rt does not read as Prisma does");
    left("await prisma.code.create({ data: { text: id } });", "gives a value to a field");
    left("return await Promise.all([prisma.book.findMany(), prisma.book.count()]);", "not awaited");
    left("return await prisma.$queryRaw`select 1`;", "has no template of `sql`");
    left("console.log(prisma);", "the client of Prisma to something else");
    left(
        "try {\n    await prisma.author.create({ data: { name: id } });\n  } catch (error) {\n    return (error as { \
         code: string }).code === \"P2002\";\n  }",
        "the code of an error",
    );
    left("const where: Prisma.BookWhereInput = {};\n  return where;", "has no template");
}

#[test]
fn a_statement_that_is_left_does_not_keep_the_others() {
    let made = made(
        "export async function all(): Promise<Book[]> {\n  return await prisma.book.findMany();\n}\nexport async \
         function raw() {\n  return await prisma.book.groupBy({ by: [\"title\"] });\n}",
    );
    let code = text(&made, "src/a.ts");
    assert!(code.contains("return await database.sql<Book>`select "), "{code}");
    assert!(code.contains("return await prisma.book.groupBy("), "{code}");
    assert!(code.contains("import { type Book, database } from \"./db.ts\";"), "{code}");
}

#[test]
fn a_schema_that_sql_does_not_have_is_left_whole() {
    let schema = SCHEMA.replace("data Json", "data Unsupported(\"circle\")");
    let code = format!("{IMPORTS}export const f = async () => await prisma.book.findMany();\n");
    let made = project(&[("prisma/schema.prisma", &schema), ("src/db.ts", CLIENT), ("src/a.ts", &code)]);
    assert!(made.report.markdown().contains("## `prisma/schema.prisma`"), "{}", made.report.markdown());
    assert_eq!(text(&made, "prisma/schema.prisma"), schema);
    assert!(text(&made, "src/a.ts").contains("await prisma.book.findMany()"));
    assert!(!made.files.iter().any(|file| file.path.starts_with("migrations/")));
}

#[test]
fn a_moment_that_changes_has_its_first_value_too() {
    let schema = SCHEMA.replace("updatedAt DateTime @updatedAt", "updatedAt DateTime @updatedAt @default(now())");
    let code = format!(
        "{IMPORTS}export const f = async () => await prisma.book.update({{ where: {{ id: \"a\" }}, data: {{ title: \
         \"b\" }} }});\n"
    );
    let made = project(&[("prisma/schema.prisma", &schema), ("src/db.ts", CLIENT), ("src/a.ts", &code)]);
    let code = text(&made, "src/a.ts");
    assert!(code.contains("set \"title\" = ${\"b\"}, \"updatedAt\" = (${new Date()}"), "{code}");
}

#[test]
fn an_index_is_the_one_that_the_schema_says_or_none() {
    let with = |own: &str| {
        let schema = SCHEMA.replace("  @@index([title])\n", &format!("  {own}\n"));
        project(&[("prisma/schema.prisma", &schema), ("src/db.ts", CLIENT)])
    };
    let named = with("@@index([title], map: \"by_title\")");
    assert!(text(&named, "migrations/0001_schema.sql").contains("create index \"by_title\" on \"books\" (\"title\");"));
    let hash = with("@@index([title], type: Hash)");
    assert!(!hash.files.iter().any(|file| file.path.starts_with("migrations/")));
    let schema =
        SCHEMA.replace("model Note {\n  id   Int  @id\n", "model Note {\n  id   Int  @id(map: \"note_key\")\n");
    let made = project(&[("prisma/schema.prisma", &schema), ("src/db.ts", CLIENT)]);
    let sql = text(&made, "migrations/0001_schema.sql");
    assert!(sql.contains("constraint \"note_key\" primary key (\"id\")"), "{sql}");
}

#[test]
fn a_file_of_sqlite_is_in_the_folder_of_the_project() {
    let schema = "datasource db {\n  provider = \"sqlite\"\n  url = \"file:./dev.db\"\n}\n\nmodel Tag {\n  id Int @id \
                  @default(autoincrement())\n  name String\n}\n";
    let client = "import { PrismaClient } from \"@prisma/client\";\n\nexport const prisma = new PrismaClient();\n";
    let code = "import { prisma } from \"./db\";\n\nexport async function f() {\n  return prisma.tag.findMany();\n}\n";
    let made = project(&[("prisma/schema.prisma", schema), ("src/db.ts", client), ("src/a.ts", code)]);
    assert!(text(&made, "src/db.ts").contains("sqlite.open(\"dev.db\")"), "{}", text(&made, "src/db.ts"));
    assert_eq!(made.database.as_deref(), Some("sqlite:dev.db"));
    assert!(text(&made, "migrations/0001_schema.sql").contains("\"id\" integer primary key autoincrement"));
    assert!(text(&made, "src/a.ts").contains("return await prisma.sql<Tag>`select \"id\", \"name\" from \"Tag\"`;"));
}
