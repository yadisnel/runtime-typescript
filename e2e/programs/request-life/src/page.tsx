// A page that is sent in parts, the last of which ends when its client leaves.
import type { Ctx } from "rt:http";
import { type JSX, render, Suspense } from "rt:ui";

async function Watching({ ctx }: { ctx: Ctx }): Promise<JSX.Element> {
  const left = Promise.withResolvers<void>();
  ctx.signal.addEventListener("abort", () => left.resolve());
  await left.promise;
  ctx.signal.throwIfAborted();
  return <b>for nobody</b>;
}

export function page(ctx: Ctx): Response {
  return render(<main>first<Suspense fallback="..."><Watching ctx={ctx} /></Suspense></main>, {
    ctx,
  });
}
