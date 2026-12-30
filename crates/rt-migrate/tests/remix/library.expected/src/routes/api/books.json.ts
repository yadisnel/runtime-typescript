import type { Ctx } from "rt:http";
import { type NewBook, add, search } from "../../app/lib/books.server.ts";

export async function GET(ctx: Ctx) {
  return ctx.json(await search(""), { headers: { "cache-control": "max-age=60" } });
}

export async function POST(ctx: Ctx) {
  const given = await ctx.body<NewBook>();
  return ctx.json(await add(given), { status: 201 });
}
