import type { Ctx } from "rt:http";
import type { JSX } from "rt:ui";
import { Card } from "../components/card.tsx";
import { allEntries } from "../lib/entries.ts";

export async function loader(ctx: Ctx) {
  const text = (ctx.url.searchParams.get("q") ?? "").toLowerCase();
  const entries = await allEntries();
  const found = entries.filter((entry) => entry.title.toLowerCase().includes(text));
  return { text, found };
}

export default function Search({ data: props }: { data: Awaited<ReturnType<typeof loader>> }): JSX.Element {
  return (
    <main>
      <form>
        <input type="search" name="q" value={props.text} />
      </form>
      {props.found.map((entry) => <Card entry={entry} />)}
    </main>
  );
}
