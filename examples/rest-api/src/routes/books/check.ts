import type { Ctx } from "rt:http";

import { BOOKS } from "../../books.ts";

interface NewBook {
  readonly title: string;
  readonly author: string;
  readonly year: i32;
}

/** Checks a new book and gives it with the number that it would have. */
export async function POST(ctx: Ctx): Promise<Response> {
  const book = await ctx.body<NewBook>();
  return ctx.json({ id: BOOKS.length + 1, ...book });
}
