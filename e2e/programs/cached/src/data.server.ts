// What the file of `SOURCE` has, which each core keeps in its cache, and the actions that say that it has changed.
import { cached, revalidatePath, revalidateTag, updateTag } from "rt:cache";
import { env } from "rt:config";
import { readText, writeText } from "rt:fs";
import { action } from "rt:http";

export const TAG = "source";
const source = env.get("SOURCE") ?? "";

/** What the file has now; the build has none. */
export async function text(): Promise<string> {
  return source === "" ? "built" : await readText(source);
}

export const value = cached(text, { tags: [TAG] });
/** It has no tag: only its time makes it old. */
export const brief = cached(text, { life: { profile: "brief" } });
/** Some kilobytes for each argument. */
export const long = cached((at: string) => `${at} `.repeat(4000));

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
