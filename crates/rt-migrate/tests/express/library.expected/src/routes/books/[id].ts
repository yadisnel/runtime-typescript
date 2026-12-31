import type { Ctx } from "rt:http";
import { deleteBooksId, getBooksId } from "../../app.ts";

export function DELETE(ctx: Ctx<{ id: string }>): Promise<Response> {
  return deleteBooksId(ctx);
}

export function GET(ctx: Ctx<{ id: string }>): Promise<Response> {
  return getBooksId(ctx);
}
