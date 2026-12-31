import type { Ctx } from "rt:http";
import { type JSX, Link, Title } from "rt:ui";

import { Where } from "../../../../where.tsx";

export default function Shown({ ctx }: { ctx: Ctx<{ id: i32 }> }): JSX.Element {
  return (
    <div id="shown">
      <Title>Photo in the feed</Title>
      <b>photo {ctx.params.id}</b> <Link id="close" href="/feed" scroll={false} prefetch="none">
        close
      </Link>
      <Where of="shown" />
    </div>
  );
}
