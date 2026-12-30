import type { Ctx } from "rt:http";
import { getProductsId, remove } from "../../handlers/products.ts";

export function DELETE(ctx: Ctx<{ id: string }>): Promise<Response> {
  return remove(ctx);
}

export function GET(ctx: Ctx<{ id: string }>): Promise<Response> {
  return getProductsId(ctx);
}
