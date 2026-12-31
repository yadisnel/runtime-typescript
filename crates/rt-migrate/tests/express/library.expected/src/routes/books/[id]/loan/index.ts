import type { Ctx } from "rt:http";
import { postBooksIdLoan } from "../../../../app.ts";

export function POST(ctx: Ctx<{ id: string }>): Promise<Response> {
  return postBooksIdLoan(ctx);
}
