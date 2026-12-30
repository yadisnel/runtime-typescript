import { type Ctx, HttpError } from "rt:http";
import type { JSX } from "rt:ui";
import { type Entry, entryOf } from "../../../lib/entries.ts";

type Props = { entry: Entry; theme: string };

export const loader = async (ctx: Ctx<{ id: string }>) => {
  const user = ctx.cookies.get("user");
  if (user === undefined) {
    return ctx.redirect("/login", 307);
  }
  const entry = await entryOf(ctx.params.id);
  if (entry === undefined) {
    throw new HttpError(404, "Not Found");
  }
  ctx.header("cache-control", "private");
  return { entry, theme: ctx.cookies.get("theme") ?? "light" };
};

export default function Edit({ data: { entry, theme }, ctx }: { data: Props; ctx: Ctx<{ id: string }> }): JSX.Element {
  return (
    <form method="post" action={`/api/entries/${ctx.params.id}`} className={theme}>
      <label htmlFor="title">Title</label>
      <input id="title" name="title" value={entry.title} />
      <button>Save</button>
    </form>
  );
}
