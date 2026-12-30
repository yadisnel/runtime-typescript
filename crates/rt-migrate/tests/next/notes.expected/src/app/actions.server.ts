import { revalidateTag } from "rt:cache";
import { type Ctx, action, redirect } from "rt:http";
import { saveNote } from "../lib/notes.ts";

export const addNote = action(async (_: Ctx, input: { text: string }): Promise<void> => {
  const text = input.text;
  await saveNote(text);
  await revalidateTag("notes");
  redirect("/");
});

export const rename = action(async (_: Ctx, note: { id: string; text: string }): Promise<string> => {
  await saveNote(note.text);
  return note.id;
});
