import type { Ctx } from "rt:http";
import type { JSX } from "rt:ui";

export async function paths(): Promise<{ slug: string }[]> {
  return [{ slug: "first" }, { slug: "a b" }];
}

export default function Post(props: { ctx: Ctx<{ slug: string }> }): JSX.Element {
  return <h1>Post {props.ctx.params.slug}</h1>;
}
