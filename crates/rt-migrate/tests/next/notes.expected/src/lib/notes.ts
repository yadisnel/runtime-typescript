import { env } from "rt:config";
import { cookies } from "next/headers";

export interface Note {
  id: string;
  text: string;
  html: string;
}

const notes: Note[] = [];
const LIMIT = env.get("NOTES_LIMIT") ?? "100";

export async function allNotes(query: string): Promise<Note[]> {
  return notes.filter((note) => note.text.includes(query)).slice(0, Number(LIMIT));
}

export async function oneNote(id: string): Promise<Note | undefined> {
  return notes.find((note) => note.id === id);
}

export async function saveNote(text: string): Promise<void> {
  notes.push({ id: `${notes.length + 1}`, text, html: `<p>${text}</p>` });
}

export async function theme(): Promise<string> {
  const store = await cookies();
  return store.get("theme")?.value ?? "light";
}
