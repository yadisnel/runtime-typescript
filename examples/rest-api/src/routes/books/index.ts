import type { Ctx } from "rt:http";

import { BOOKS } from "../../books.ts";

interface Filter {
  readonly author?: string;
  /** The first year. */
  readonly from?: i32;
}

export function GET(ctx: Ctx): Response {
  const { author, from } = ctx.query<Filter>();
  const books = BOOKS.filter((book) =>
    (author === undefined || book.author === author) && (from === undefined || book.year >= from));
  return ctx.json(books);
}
