// What the file of `SOURCE` has, which each core keeps in its cache (066), and the actions that say that it has changed.
import { cached, revalidatePath, revalidateTag, updateTag } from "rt:cache";
import { env } from "rt:config";
import { readText, writeText } from "rt:fs";
import { action } from "rt:http";

const TAG = "source";
const source = env.get("SOURCE") ?? "";

export const value = cached(async () => await readText(source), { tags: [TAG] });

/** Writes a text, and the requests that come after it find it. */
export const write = action(async (_, text: string) => {
  await writeText(source, text);
  await updateTag(TAG);
  return text;
});

/** The same for the requests of a path only. */
export const writeFor = action(async (_, one: { path: string; text: string }) => {
  await writeText(source, one.text);
  await revalidatePath(one.path);
  return one.text;
});

/** The same, where the next request of each core still gets the old text. */
export const writeLater = action(async (_, text: string) => {
  await writeText(source, text);
  await revalidateTag(TAG);
  return text;
});
