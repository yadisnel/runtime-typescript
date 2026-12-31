// The encodings and the signals that a program may give to `rt:fs`.
import { path, readText, tempDir, watch, writeFile, writeText } from "rt:fs";

const lines: string[] = [];

/** What an operation gives or why it fails. */
async function tried<T>(name: string, action: () => Promise<T>): Promise<void> {
  try {
    lines.push(`${name}: ${await action()}`);
  } catch (error) {
    lines.push(`${name}: ${error instanceof RangeError ? error.code ?? error.message : "another error"}`);
  }
}

async function encodings(root: string): Promise<void> {
  const file = path.join(root, "text");
  await writeFile(file, new Uint8Array([0xe9, 0x80]));
  await tried("latin1", () => readText(file, "latin1"));
  await tried("another", () => readText(file, "no-such-encoding"));
  await writeFile(file, new Uint8Array([0xff, 0xfe, 0x61, 0, 0xf1, 0]));
  await tried("a mark", async () => JSON.stringify(await readText(file, "utf-16le")));
  await writeText(file, "\ufeff\ufeffa");
  await tried("two marks", async () => JSON.stringify(await readText(file)));
}

async function watched(root: string): Promise<void> {
  await tried("watch", async () => {
    for await (const _ of watch(root, { signal: AbortSignal.abort(new RangeError("enough")) })) {
      return "an event";
    }
    return "the end";
  });
}

export async function run(): Promise<string> {
  await using folder = await tempDir("rt-options-");
  await encodings(folder.path);
  await watched(folder.path);
  return lines.join("\n");
}
