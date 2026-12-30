import { type Ctx, HttpError } from "rt:http";
import type { JSX } from "rt:ui";
import Like from "../../../components/like.tsx";
import { allEntries, entryOf } from "../../../lib/entries.ts";

export const paths = async (): Promise<{ id: string }[]> => {
  const entries = await allEntries();
  return entries.map((entry) => ({ id: entry.id }));
};

export const prerender = true;

export const loader = async (ctx: Ctx<{ id: string }>) => {
  const id = ctx.params.id;
  const entry = await entryOf(id);
  if (entry === undefined) {
    throw new HttpError(404, "Not Found");
  }
  return { entry };
};

export default function EntryPage({ data: { entry } }: { data: Awaited<ReturnType<typeof loader>> }): JSX.Element {
  return (
    <article>
      <h1>{entry.title}</h1>
      <p>{entry.text}</p>
      <Like id={entry.id} />
    </article>
  );
}
