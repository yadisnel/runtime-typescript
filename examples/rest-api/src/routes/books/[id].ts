import { type Ctx, HttpError } from "rt:http";

import { BOOKS } from "../../books.ts";

export function GET(ctx: Ctx<{ id: i32 }>): Response {
  const book = BOOKS.find(({ id }) => id === ctx.params.id);
  if (book === undefined) {
    throw new HttpError(404, `There is no book ${ctx.params.id}`);
  }
  return ctx.json(book);
}
