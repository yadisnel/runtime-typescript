import type { Ctx } from "rt:http";
import { type JSX, type Loader, Suspense, Title } from "rt:ui";

interface Of {
  team: string;
  id: i32;
}

async function Late({ id }: { id: i32 }): Promise<JSX.Element> {
  await new Promise<void>((resolve) => {
    setTimeout(resolve, 300);
  });
  return <b id="late">late {id}</b>;
}

export const loader: Loader<Of, string> = (ctx) => `task ${ctx.params.id} of ${ctx.params.team}`;

export default function Task({ ctx, data }: { ctx: Ctx<Of>; data: string }): JSX.Element {
  return (
    <main>
      <Title>{data}</Title>
      <h1>{data}</h1>
      <Suspense fallback={<i id="waits">waits</i>}><Late id={ctx.params.id} /></Suspense>
    </main>
  );
}
