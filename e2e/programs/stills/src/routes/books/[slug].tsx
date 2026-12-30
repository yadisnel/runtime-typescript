import type { Ctx } from "rt:http";
import type { JSX } from "rt:ui";

export const prerender = true;

export async function paths(): Promise<{ slug: string }[]> {
  return [{ slug: "kindred" }, { slug: "the waves" }];
}

let made = 0;

export default function Book(props: { ctx: Ctx<{ slug: string }> }): JSX.Element {
  made += 1;
  return <h1>{props.ctx.params.slug} {made}</h1>;
}
