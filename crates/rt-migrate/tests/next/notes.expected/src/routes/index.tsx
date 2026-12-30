import type { Ctx } from "rt:http";
import { Form, type JSX } from "rt:ui";
import { Counter } from "../components/counter.tsx";
import { allNotes } from "../lib/notes.ts";
import { addNote } from "../app/actions.server.ts";

export const revalidate = "60s";

export default async function Page({ ctx }: { ctx: Ctx }): Promise<JSX.Element> {
  const q = ctx.url.searchParams.get("q") ?? "";
  const notes = await allNotes(q);
  return (
    <main>
      <h1>Notes</h1>
      <Form action={addNote}>
        <input name="text" required />
        <button type="submit">Add</button>
      </Form>
      <ul>
        {notes.map((note) => (
          <li>
            <a href={`/notes/${note.id}`}>{note.text}</a>
          </li>
        ))}
      </ul>
      <Counter start={notes.length} />
    </main>
  );
}
