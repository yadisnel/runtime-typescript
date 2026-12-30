import type { Ctx } from "rt:http";
import { add, all, drop, find, type NewProduct } from "../lib/products.ts";

/** The products whose name has a word. */
export async function getProducts(ctx: Ctx): Promise<Response> {
  const word = (ctx.url.searchParams.get("word") ?? undefined) as string | undefined;
  return ctx.json(await all(word));
}

export async function getProductsId(ctx: Ctx<{ id: string }>): Promise<Response> {
  try {
    const product = await find(ctx.params.id);
    if (!product) {
      return ctx.json({ error: "not found" }, { status: 404 });
    }
    return ctx.json(product);
  } catch (error) {
    throw error;
  }
}

export async function postProducts(ctx: Ctx): Promise<Response> {
  const { name, price } = await ctx.body<NewProduct>();
  if (name === "") {
    return ctx.json({ error: "a product has a name" }, { status: 400 });
  } else {
    return ctx.json(await add({ name, price }), { status: 201 });
  }
}

export async function remove(ctx: Ctx<{ id: string }>): Promise<Response> {
  const isDone = await drop(ctx.params.id);
  return ctx.status(isDone ? 204 : 404);
}
