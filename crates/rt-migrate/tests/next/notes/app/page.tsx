import Link from "next/link";
import { Counter } from "@/components/counter";
import { allNotes } from "@/lib/notes";
import { addNote } from "./actions";

export const revalidate = 60;

interface Props {
  searchParams: Promise<{ q?: string }>;
}

export default async function Page({ searchParams }: Props) {
  const { q = "" } = await searchParams;
  const notes = await allNotes(q);
  return (
    <main>
      <h1>Notes</h1>
      <form action={addNote}>
        <input name="text" required />
        <button type="submit">Add</button>
      </form>
      <ul>
        {notes.map((note) => (
          <li key={note.id}>
            <Link href={`/notes/${note.id}`}>{note.text}</Link>
          </li>
        ))}
      </ul>
      <Counter start={notes.length} />
    </main>
  );
}
