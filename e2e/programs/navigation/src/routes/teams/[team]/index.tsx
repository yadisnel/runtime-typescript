import type { Ctx, Metadata } from "rt:http";
import type { JSX } from "rt:ui";

type OfTeam = Ctx<{ team: string }>;

export function generateMetadata(ctx: OfTeam): Metadata {
  return { title: `Team ${ctx.params.team}` };
}

export default function Team({ ctx }: { ctx: OfTeam }): JSX.Element {
  return (
    <main>
      <h1>team {ctx.params.team}</h1>
      <div style="height: 4000px"></div>
      <p id="end">end</p>
    </main>
  );
}
