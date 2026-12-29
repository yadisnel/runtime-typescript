import type { Ctx } from "rt:http";
import { getProducts, postProducts } from "../../handlers/products.ts";

export function GET(ctx: Ctx): Promise<Response> {
  return getProducts(ctx);
}

export function POST(ctx: Ctx): Promise<Response> {
  return postProducts(ctx);
}
