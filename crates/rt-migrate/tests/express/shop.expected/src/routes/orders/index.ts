import type { Ctx } from "rt:http";
import { getOrders, postOrders } from "../../handlers/orders.ts";
import { requireKey } from "../../lib/steps.ts";

export function GET(ctx: Ctx): Response {
  return getOrders(ctx);
}

export function POST(ctx: Ctx): Promise<Response> | Response {
  return requireKey(ctx, async () => postOrders(ctx));
}
