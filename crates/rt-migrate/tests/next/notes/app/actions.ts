"use server";

import { revalidateTag } from "next/cache";
import { redirect } from "next/navigation";
import { saveNote } from "@/lib/notes";

export async function addNote(data: FormData): Promise<void> {
  const text = data.get("text") as string;
  await saveNote(text);
  revalidateTag("notes");
  redirect("/");
}

export const rename = async (note: { id: string; text: string }): Promise<string> => {
  await saveNote(note.text);
  return note.id;
};
