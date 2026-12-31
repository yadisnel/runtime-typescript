import type { Author } from "./schema.ts";
import { db } from "./db.ts";
import type { NewBook } from "./input.ts";
import { type Book } from "./schema.ts";

/** The books whose title has a text, the longest ones first. */
export async function found(text: string, pages: number) {
  return await db.sql<{ id: number; title: string; author: string }>`select "books"."id", "books"."title", "authors"."name" as "author" from "books" join "authors" on "books"."author_id" = "authors"."id" where ("books"."title" like ${`%${text}%`} and "books"."pages" >= ${pages}) order by "books"."pages" desc, "books"."title" limit 20`;
}

export async function byId(id: number): Promise<Book | undefined> {
  const [book] = await db.sql<Book>`select "id", "title", "author_id" as "authorId", "pages", "is_lent" as "isLent" from "books" where "id" = ${id}`;
  return book;
}

export async function added(book: NewBook): Promise<Book | undefined> {
  const [own] = await db.sql<Book>`insert into "books" ("title", "author_id", "pages") values (${book.title}, ${book.authorId}, ${book.pages}) returning "id", "title", "author_id" as "authorId", "pages", "is_lent" as "isLent"`;
  return own;
}

/** Lends a book; nothing when somebody has it. */
export async function lent(id: number): Promise<Book | undefined> {
  return await db.transaction(async (tx) => {
    const [own] = await tx.sql<Book>`select "id", "title", "author_id" as "authorId", "pages", "is_lent" as "isLent" from "books" where ("id" = ${id} and "is_lent" = ${false})`;
    if (own === undefined) {
      return undefined;
    }
    const [book] = await tx.sql<Book>`update "books" set "is_lent" = ${true} where "id" = ${id} returning "id", "title", "author_id" as "authorId", "pages", "is_lent" as "isLent"`;
    return book;
  });
}

export async function removed(id: number): Promise<void> {
  await db.sql`delete from "books" where "id" = ${id}`;
}

export async function addedAuthor(name: string) {
  const [author] = await db.sql<Author>`insert into "authors" ("name") values (${name}) returning "id", "name"`;
  return author;
}
