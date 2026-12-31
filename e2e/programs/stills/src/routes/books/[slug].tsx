import type { Ctx } from "rt:http";
import { type JSX, Script } from "rt:ui";

export const prerender = true;

export async function paths(): Promise<{ slug: string }[]> {
  return [{ slug: "kindred" }, { slug: "the waves" }];
}

/** What a script of the page does when it has loaded. */
const MARK = 'document.documentElement.dataset.read = "yes"';

let made = 0;

export default function Book(props: { ctx: Ctx<{ slug: string }> }): JSX.Element {
  made += 1;
  return (
    <main>
      <h1>{props.ctx.params.slug} {made}</h1>
      <Script strategy="lazyOnload">{MARK}</Script>
    </main>
  );
}
