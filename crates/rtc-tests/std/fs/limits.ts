// What `rt:fs` does with the numbers and the streams that a program may give it.
import {
  chmod,
  chown,
  exists,
  FsError,
  mkdir,
  open,
  path,
  readFile,
  readText,
  stat,
  tempDir,
  writeFile,
  writeText,
} from "rt:fs";

const lines: string[] = [];

/** What an operation gives or why it fails, with `root` as `$`. */
async function tried<T>(name: string, root: string, action: () => Promise<T>): Promise<void> {
  let result = "";
  try {
    result = `${await action()}`;
  } catch (error) {
    if (error instanceof FsError) {
      result = `${error.code} ${error.syscall} ${error.path}`;
    } else {
      result = error instanceof Error ? `${error.name} ${error.code}` : "another error";
    }
  }
  lines.push(`${name}: ${result.replaceAll(root, "$")}`);
}

async function numbers(root: string): Promise<void> {
  const file = path.join(root, "numbers");
  await writeText(file, "0123456789");
  await using handle = await open(file, "r+");
  await tried("truncate", root, () => handle.truncate(-1));
  await tried("write", root, () => handle.write("x", -2));
  await tried("read", root, () => handle.read(new Uint8Array(1), -2));
  await tried("readable", root, () => new Response(handle.readable({ start: -2 })).text());
  await tried("from where it was", root, () => new Response(handle.readable({ start: -1 })).text());
  await tried("what is there", root, () => readText(file));
  await tried("chmod", root, () => chmod(file, -1));
  await tried("mkdir", root, () => mkdir(path.join(root, "d"), { mode: -2 }));
  await tried("open", root, () => open(path.join(root, "new"), "w", { mode: -2 }));
  await tried("writeFile", root, () => writeFile(path.join(root, "new"), "", { mode: -2 }));
  await tried("nothing new", root, async () => `${await exists(path.join(root, "new"))} ${await exists(path.join(root, "d"))}`);
  const { uid, gid, mode } = await stat(file);
  await chown(file, uid, gid);
  await chown(file, -1, -1);
  const after = await stat(file);
  lines.push(`the same owner: ${after.uid === uid && after.gid === gid && after.mode === mode}`);
}

/** The parts of a file that its owner may only read go to the file that the first one opened. */
async function oneFile(root: string): Promise<void> {
  const file = path.join(root, "read-only");
  const parts = ReadableStream.from(["a", "b", "c"].map((part) => new TextEncoder().encode(part)));
  await tried("a stream", root, async () => {
    await writeFile(file, parts, { mode: 0o400 });
    return `${await readText(file)} ${(await stat(file)).mode & 0o777}`;
  });
  const kept = path.join(root, "kept");
  await writeText(kept, "kept");
  const broken = new ReadableStream<Uint8Array>({ pull: (controller) => controller.error(new RangeError("broken")) });
  await tried("a stream without a part", root, () => writeFile(kept, broken));
  await tried("what it leaves", root, async () => (await readFile(kept)).length);
}

export async function run(): Promise<string> {
  await using folder = await tempDir("rt-limits-");
  await numbers(folder.path);
  await oneFile(folder.path);
  return lines.join("\n");
}
