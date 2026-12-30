import { cachedComponent, cacheTag, revalidateTag } from "rt:cache";
import type { Ctx } from "rt:http";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";
import { type JSX, Suspense } from "rt:ui";

export const prerender = "partial";

let version = 0;

const Offers = cachedComponent(async (): Promise<JSX.Element> => {
  cacheTag("offers");
  version += 1;
  return <p>Offers {version}</p>;
});

/** What is in the cart of the visitor, which takes a while. */
async function Items(props: { ctx: Ctx }): Promise<JSX.Element> {
  const name = props.ctx.cookies.get("name") ?? "nobody";
  await sleep(Duration.parse("500ms"));
  if (props.ctx.cookies.get("buys") !== undefined) {
    await revalidateTag("offers");
  }
  return <b>The cart of {name}</b>;
}

export default function Cart(props: { ctx: Ctx }): JSX.Element {
  return (
    <main>
      <h1>Cart</h1>
      <Offers />
      <Suspense fallback={<i>One moment</i>}><Items ctx={props.ctx} /></Suspense>
    </main>
  );
}
