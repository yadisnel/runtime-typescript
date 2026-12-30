import { type Ctx, HttpError } from "rt:http";

export function GET(ctx: Ctx<{ id: string }>): Response {
  if (ctx.params.id === "0") {
    throw new HttpError(503, "There is no stock");
  }
  return ctx.text(`stock of ${ctx.params.id}`);
}
