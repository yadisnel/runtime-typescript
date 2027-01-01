import { type Ctx, HttpError } from "rt:http";

import { type Draft, find, put, remove } from "../../books.ts";

type Params = { id: i32 };

function missing(id: i32): HttpError {
  return new HttpError(404, `There is no book ${id}`);
}

export async function GET(ctx: Ctx<Params>): Promise<Response> {
  const { id } = ctx.params;
  const book = await find(id);
  if (book === undefined) {
    throw missing(id);
  }
  return ctx.json(book);
}

/** Writes the book of a number, which may be new. */
export async function PUT(ctx: Ctx<Params>): Promise<Response> {
  const { id } = ctx.params;
  const draft = await ctx.body<Draft>();
  const isNew = await put(id, draft);
  return ctx.json({ id, ...draft }, { status: isNew ? 201 : 200 });
}

export async function DELETE(ctx: Ctx<Params>): Promise<Response> {
  const { id } = ctx.params;
  if (!(await remove(id))) {
    throw missing(id);
  }
  return new Response(null, { status: 204 });
}
