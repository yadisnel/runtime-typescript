import { type Ctx, HttpError } from "rt:http";
import { sql } from "rt:sql";
import type { MaxLength, Min, MinLength } from "rt:validate";

import "../../../config.ts";

interface NewItem {
  name: string & MinLength<1> & MaxLength<100>;
  units: i32 & Min<0>;
}

interface Item extends NewItem {
  id: i32;
}

const NOT_FOUND = 404;
const NO_CONTENT = 204;

export async function GET(ctx: Ctx<{ id: i32 }>): Promise<Response> {
  const { id } = ctx.params;
  const item = await sql<Item>`select id, name, units from items where id = ${id}`.maybeOne();
  if (item === undefined) {
    throw new HttpError(NOT_FOUND, `There is no item ${id}`);
  }
  return ctx.json(item);
}

/** Makes the item, or changes the one that has its number. */
export async function PUT(ctx: Ctx<{ id: i32 }>): Promise<Response> {
  const { id } = ctx.params;
  const { name, units } = await ctx.body<NewItem>();
  await sql`
    insert into items (id, name, units) values (${id}, ${name}, ${units})
    on conflict (id) do update set name = excluded.name, units = excluded.units
  `.exec();
  return ctx.json({ id, name, units });
}

export async function DELETE(ctx: Ctx<{ id: i32 }>): Promise<Response> {
  const { id } = ctx.params;
  const { rowsAffected } = await sql`delete from items where id = ${id}`.exec();
  if (rowsAffected === 0) {
    throw new HttpError(NOT_FOUND, `There is no item ${id}`);
  }
  return new Response(null, { status: NO_CONTENT });
}
