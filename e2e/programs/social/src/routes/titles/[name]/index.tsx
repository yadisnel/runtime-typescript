import type { Ctx } from "rt:http";
import type { JSX } from "rt:ui";

import { titleOf } from "../../../titles.ts";

export default function Titled({ ctx }: { ctx: Ctx<{ name: string }> }): JSX.Element {
  return <h1>{titleOf(ctx.params.name)}</h1>;
}
