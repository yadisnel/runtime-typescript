import type { Ctx } from "rt:http";

let requests = 0;

export function requestId(ctx: Ctx, next: () => Promise<Response>): Promise<Response> | Response {
  requests += 1;
  ctx.header("x-request-id", String(requests));
  return next();
}

export function requireKey(ctx: Ctx, next: () => Promise<Response>): Promise<Response> | Response {
  if ((ctx.headers.get("x-api-key") ?? undefined) !== "secret") {
    return ctx.json({ error: "a key is needed" }, { status: 401 });
  }
  return next();
}
