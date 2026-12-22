import { readText } from "rt:fs";

export async function text(): Promise<string> {
  return await readText("notes.txt");
}
