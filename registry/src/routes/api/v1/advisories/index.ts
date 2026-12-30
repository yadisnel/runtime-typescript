import type { Ctx } from "rt:http";
import { Timestamp } from "rt:time";

import { administrator } from "../../../../server/accounts.ts";
import { add, feed, type NewAdvisory } from "../../../../server/advisories.ts";
import { badRequest } from "../../../../server/problems.ts";

const CREATED = 201;

function instantIn(text: string): Timestamp {
  try {
    return Timestamp.parse(text);
  } catch {
    throw badRequest("`since` is not an instant, as 2026-12-29T10:00:00Z");
  }
}

export async function GET(ctx: Ctx): Promise<Response> {
  const { since } = ctx.query<{ since?: string }>();
  return ctx.json({ advisories: await feed(since === undefined ? null : instantIn(since)) });
}

export async function POST(ctx: Ctx): Promise<Response> {
  const { id } = await administrator(ctx);
  return ctx.json(await add(await ctx.body<NewAdvisory>(), id), { status: CREATED });
}
