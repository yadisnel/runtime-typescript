import type { Ctx } from "rt:http";

// Whether the shop is open.
export function getHealth(ctx: Ctx): Response {
  return ctx.json({ ok: true });
}

function onErrorAnswer(err: Error, ctx: Ctx): Response {
  return ctx.json({ error: err.message }, { status: 500 });
}

export async function onError(ctx: Ctx, next: () => Promise<Response>): Promise<Response> {
  try {
    return await next();
  } catch (error) {
    if (!(error instanceof Error)) {
      throw error;
    }
    return onErrorAnswer(error, ctx);
  }
}
