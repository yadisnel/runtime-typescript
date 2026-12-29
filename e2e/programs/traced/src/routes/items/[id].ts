// A request with two queries, and another one to this same server (053 SC-003).
import { type Ctx, httpClient } from "rt:http";
import { sqlite } from "rt:sqlite";

const db = sqlite.open(":memory:");
const client = httpClient({ allowPrivate: true });

export async function GET(ctx: Ctx<{ id: string }>): Promise<Response> {
  await db.sql`create table if not exists items (id integer primary key)`;
  await db.sql`insert or ignore into items (id) values (${ctx.params.id})`;
  const answer = await client.get(new URL(`/stock/${ctx.params.id}?key=hidden`, ctx.url));
  return ctx.text(await answer.text());
}
