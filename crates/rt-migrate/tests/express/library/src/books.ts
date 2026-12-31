import { and, asc, desc, eq, gte, like } from "drizzle-orm";
import { db } from "./db";
import type { NewBook } from "./input";
import { authors, type Book, books } from "./schema";

/** The books whose title has a text, the longest ones first. */
export async function found(text: string, pages: number) {
  return db
    .select({ id: books.id, title: books.title, author: authors.name })
    .from(books)
    .innerJoin(authors, eq(books.authorId, authors.id))
    .where(and(like(books.title, `%${text}%`), gte(books.pages, pages)))
    .orderBy(desc(books.pages), asc(books.title))
    .limit(20);
}

export async function byId(id: number): Promise<Book | undefined> {
  const [book] = await db.select().from(books).where(eq(books.id, id));
  return book;
}

export async function added(book: NewBook): Promise<Book | undefined> {
  const [own] = await db.insert(books).values(book).returning();
  return own;
}

/** Lends a book; nothing when somebody has it. */
export async function lent(id: number): Promise<Book | undefined> {
  return await db.transaction(async (tx) => {
    const [own] = await tx.select().from(books).where(and(eq(books.id, id), eq(books.isLent, false)));
    if (own === undefined) {
      return undefined;
    }
    const [book] = await tx.update(books).set({ isLent: true }).where(eq(books.id, id)).returning();
    return book;
  });
}

export async function removed(id: number): Promise<void> {
  await db.delete(books).where(eq(books.id, id));
}

export async function addedAuthor(name: string) {
  const [author] = await db.insert(authors).values({ name }).returning();
  return author;
}
