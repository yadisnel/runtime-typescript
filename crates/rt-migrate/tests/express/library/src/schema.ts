import { index, integer, sqliteTable, text } from "drizzle-orm/sqlite-core";

export const authors = sqliteTable("authors", {
  id: integer("id").primaryKey({ autoIncrement: true }),
  name: text("name").notNull().unique(),
});

export const books = sqliteTable("books", {
  id: integer("id").primaryKey({ autoIncrement: true }),
  title: text("title").notNull(),
  authorId: integer("author_id").notNull().references(() => authors.id, { onDelete: "cascade" }),
  pages: integer("pages"),
  isLent: integer("is_lent", { mode: "boolean" }).notNull().default(false),
}, (t) => [
  index("books_title").on(t.title),
]);

export type Author = typeof authors.$inferSelect;
export type Book = typeof books.$inferSelect;
