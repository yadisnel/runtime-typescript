import type { Ctx } from "rt:http";
import { type JSX, Title } from "rt:ui";

export default function Photo({ ctx }: { ctx: Ctx<{ id: i32 }> }): JSX.Element {
  return (<main><Title>Photo</Title><h1>photo {ctx.params.id}</h1></main>);
}
