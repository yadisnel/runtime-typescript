import type { Ctx } from "rt:http";
import { addEntry, allEntries } from "../../../lib/entries.ts";

type NewEntry = { title: string; text: string };

async function handler(ctx: Ctx): Promise<Response> {
  switch (ctx.method) {
    case "GET":
      return ctx.json(await allEntries(), { status: 200 });
    case "POST": {
      const given = await ctx.body<NewEntry>();
      return ctx.json(await addEntry(given.title, given.text), { status: 201 });
    }
    default:
      ctx.header("Allow", ["GET", "POST"].join(", "));
      return ctx.json({ error: "There is no such method" }, { status: 405 });
  }
}

export const GET = handler;
export const POST = handler;
