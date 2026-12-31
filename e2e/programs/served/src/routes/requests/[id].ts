// What a handler reads of its request.
import type { Ctx } from "rt:http";

interface Item {
  title: string;
  count: i32;
}

export function GET(ctx: Ctx<{ id: i32 }, { reader: string }>): Response {
  const { page = 1 } = ctx.query<{ page?: i32 }>();
  return ctx.json({
    id: ctx.params.id,
    page,
    method: ctx.method,
    url: ctx.url.href,
    agent: ctx.headers.get("user-agent"),
    ip: ctx.ip,
    trace: ctx.traceId,
    reader: ctx.state.reader,
    isSame: ctx.get("reader") === ctx.state.reader && ctx.req.url === ctx.url.href,
    isAborted: ctx.signal.aborted,
  });
}

export async function POST(ctx: Ctx<{ id: i32 }>): Promise<Response> {
  const { title, count } = await ctx.body<Item>();
  return ctx.json({ id: ctx.params.id, title, next: count + 1 }, { status: 201 });
}
