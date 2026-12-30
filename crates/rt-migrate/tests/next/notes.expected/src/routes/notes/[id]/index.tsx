import { type Ctx, HttpError, type Metadata } from "rt:http";
import { type JSX, unsafeHTML } from "rt:ui";
import { oneNote } from "../../../lib/notes.ts";

export async function generateMetadata(ctx: Ctx<{ id: string }>): Promise<Metadata> {
  const { id } = ctx.params;
  const note = await oneNote(id);
  return { title: note?.text ?? "Nothing" };
}

export default async function NotePage({ ctx }: { ctx: Ctx<{ id: string }> }): Promise<JSX.Element> {
  const { id } = ctx.params;
  const note = await oneNote(id);
  if (!note) {
    throw new HttpError(404, "Not Found");
  }
  return (
    <article>
      <img src="/note.png" alt="" width={40} height={40} />
      <div>{unsafeHTML(note.html)}</div>
    </article>
  );
}
