import type { Ctx } from "rt:http";
import { getBooks, postBooks } from "../../app.ts";

export function GET(ctx: Ctx): Promise<Response> {
  return getBooks(ctx);
}

export function POST(ctx: Ctx): Promise<Response> {
  return postBooks(ctx);
}
