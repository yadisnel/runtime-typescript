import type { Ctx } from "rt:http";
import { getOrdersOld } from "../../../handlers/orders.ts";

export function GET(ctx: Ctx): Response {
  return getOrdersOld(ctx);
}
