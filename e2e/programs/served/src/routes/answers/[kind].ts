// The answers that a handler gives.
import { type Ctx, HttpError } from "rt:http";

async function* parts(): AsyncGenerator<string> {
  yield "one ";
  await new Promise<void>((resolve) => setTimeout(resolve, 20));
  yield "two";
}

export function GET(ctx: Ctx<{ kind: string }>): Response {
  switch (ctx.params.kind) {
    case "text":
      ctx.header("x-part", "1");
      ctx.header("x-part", "2");
      return ctx.text("año");
    case "page":
      return ctx.html(`<script nonce="${ctx.cspNonce}">1</script>`);
    case "parts":
      return ctx.stream(parts(), { headers: { "content-type": "text/plain" } });
    case "status":
      return ctx.status(418, "short and stout");
    case "empty":
      return ctx.status(204);
    case "refused":
      throw new HttpError(409, "It is taken", { headers: { "x-by": "the handler" } });
    case "here":
      return ctx.redirect("text?a=ñ");
    case "away":
      return ctx.redirect("https://example.com/");
    case "known":
      return ctx.redirect("https://example.com/", 308, { hosts: ["example.com"] });
    default:
      return ctx.notFound();
  }
}
