import type { Ctx } from "rt:http";
import { type JSX, Link } from "rt:ui";

import { Where } from "../../../where.tsx";

interface Props {
  children: JSX.Element;
  ctx: Ctx;
}

export default function Team({ children, ctx }: Props): JSX.Element {
  const [, , team = ""] = ctx.url.pathname.split("/");
  return (
    <section id="team">
      <h2>{team}</h2>
      <Link id="to-task" href={`/teams/${team}/tasks/7`} prefetch="none">task</Link>
      <Where of="team" />
      {children}
    </section>
  );
}
