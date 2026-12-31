import type { Ctx } from "rt:http";
import { tryValidate } from "rt:validate";
import { added, addedAuthor, byId, found, lent, removed } from "./books.ts";
import { type NewAuthor, type NewBook } from "./input.ts";

export async function getBooks(ctx: Ctx): Promise<Response> {
  return ctx.json(await found(String((ctx.url.searchParams.get("text") ?? undefined) ?? ""), Number((ctx.url.searchParams.get("pages") ?? undefined) ?? 0)));
}

export async function getBooksId(ctx: Ctx<{ id: string }>): Promise<Response> {
  const book = await byId(Number(ctx.params.id));
  if (book === undefined) {
    return ctx.json({ error: "there is no such book" }, { status: 404 });
  }
  return ctx.json(book);
}

export async function postBooks(ctx: Ctx): Promise<Response> {
  const read = tryValidate<NewBook>(await ctx.body<unknown>());
  if (!read.ok) {
    return ctx.json({ error: "the book is not right" }, { status: 400 });
  }
  return ctx.json(await added(read.value), { status: 201 });
}

export async function postBooksIdLoan(ctx: Ctx<{ id: string }>): Promise<Response> {
  const book = await lent(Number(ctx.params.id));
  if (book === undefined) {
    return ctx.json({ error: "nobody can take it" }, { status: 409 });
  }
  return ctx.json(book);
}

export async function deleteBooksId(ctx: Ctx<{ id: string }>): Promise<Response> {
  await removed(Number(ctx.params.id));
  return ctx.status(204);
}

export async function postAuthors(ctx: Ctx): Promise<Response> {
  const read = tryValidate<NewAuthor>(await ctx.body<unknown>());
  if (!read.ok) {
    return ctx.json({ error: "the author is not right" }, { status: 400 });
  }
  return ctx.json(await addedAuthor(read.value.name), { status: 201 });
}
