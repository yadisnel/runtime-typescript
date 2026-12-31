import type { Ctx } from "rt:http";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";
import { type JSX, Suspense } from "rt:ui";

export const prerender = "partial";

/** What only a request has, which takes a while. */
async function Visitor(props: { ctx: Ctx }): Promise<JSX.Element> {
  await sleep(Duration.parse("100ms"));
  return <b>{props.ctx.cookies.get("name") ?? "nobody"}</b>;
}

export default function Holes(props: { ctx: Ctx }): JSX.Element {
  return (
    <main>
      <h1>A page with a hole</h1>
      <Suspense fallback={<i>One moment</i>}><Visitor ctx={props.ctx} /></Suspense>
    </main>
  );
}
