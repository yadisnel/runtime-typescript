import type { Ctx } from "rt:http";

import { many } from "../many.ts";

/** Sends 1 GiB to the server of `to` and gives what it says, or the error of a request that ends after `for` ms. */
export async function GET(ctx: Ctx): Promise<Response> {
  const { searchParams } = ctx.url;
  const signal = AbortSignal.timeout(Number(searchParams.get("for") ?? "600000"));
  try {
    const answer = await fetch(searchParams.get("to") ?? "", {
      method: "POST",
      body: many(),
      signal,
    });
    return ctx.text(await answer.text());
  } catch (error) {
    return ctx.text(error instanceof Error ? error.name : String(error));
  }
}
