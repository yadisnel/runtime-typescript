// Whole files and their names.

import { Bytes, bytesOver, partOfAny } from "../bytes/bytes.ts";
import { json } from "../json/mod.ts";
import type { Call } from "../lang/calls.ts";
import {
  answered,
  APPENDS,
  checked,
  COPY,
  CREATES,
  done,
  EMPTIES,
  endNow,
  EXISTS,
  fsCall,
  HANDLE_CLOSE,
  HANDLE_SYNC,
  HANDLE_WRITE,
  MAKE_FOLDER,
  MAKE_LINK,
  NONE,
  numberFrom,
  OPEN,
  pathCall,
  READ,
  READ_LINK,
  REAL_PATH,
  REMOVE,
  RENAME,
  SET_MODE,
  SET_OWNER,
  textFrom,
  WRITE,
  WRITES,
} from "./calls.ts";
import { wrapped } from "./native.ts";
import { fromFileUrl } from "./path.ts";

const BYTE_ORDER_MARK = "\ufeff";
const UTF_8 = "utf-8";

interface WriteOptions {
  mode?: i32;
  append?: boolean;
  atomic?: boolean;
  sync?: boolean;
}

/** The path that a text or a `file:` URL names. */
export function pathOf(path: string | URL): string {
  return typeof path === "string" ? path : fromFileUrl(path);
}

/** What the operations take for a mode. */
export function modeOf(mode: i32 | undefined): i64 {
  return mode === undefined ? NONE : wrapped<i32, i64>(mode);
}

/** The bytes of data to write; those of a text are its UTF-8. */
export function dataOf(data: Bytes | Uint8Array | string): Bytes | Uint8Array {
  return typeof data === "string" ? Bytes.from(data) : data;
}

/** Runs a call that gives bytes and how many they are. */
export async function bytesFrom(call: Call, signal?: AbortSignal): Promise<Bytes> {
  await answered(call, signal);
  const bytes = bytesOver({ bytes: call.bytesAt(0), start: 0, length: call.numberAt(0) });
  call.end();
  return bytes;
}

/**
 * The bytes of a whole file.
 * @example
 * ```ts
 * await using file = await tempFile();
 * await writeText(file.path, "hello");
 * const bytes = await readFile(file.path);
 * console.log(bytes.length); // 5
 * ```
 */
export async function readFile(path: string | URL, options: { signal?: AbortSignal } = {}): Promise<
  Bytes
> {
  return await bytesFrom(pathCall(READ, pathOf(path)), options.signal);
}

/**
 * The text of a whole file, in UTF-8 or in the encoding that you name.
 * @example
 * ```ts
 * await using file = await tempFile();
 * await writeText(file.path, "hello");
 * console.log(await readText(file.path)); // hello
 * ```
 */
export async function readText(path: string | URL, encoding: string = UTF_8): Promise<string> {
  const decoder = encoding === UTF_8 ? undefined : new TextDecoder(encoding);
  const bytes = await readFile(path);
  if (decoder !== undefined) {
    return decoder.decode(bytes.toUint8Array());
  }
  const text = bytes.toText();
  return text.startsWith(BYTE_ORDER_MARK) ? text.slice(1) : text;
}

/**
 * The value of a file of JSON, which is checked against the type that you give.
 * @example
 * ```ts
 * interface Settings { port: i32 }
 * await using file = await tempFile();
 * await writeText(file.path, '{"port":8080}');
 * console.log((await readJson<Settings>(file.path)).port); // 8080
 * ```
 */
export async function readJson<T>(path: string | URL): Promise<T> {
  return json.parse<T>(await readText(path));
}

/**
 * Writes the parts of a stream as they come, all to the file that the first one opens: another program may give the path
 * to another file, and the mode of the new one may not let it be opened again.
 */
async function writeParts(
  path: string,
  parts: ReadableStream<Uint8Array>,
  options: WriteOptions,
): Promise<void> {
  const how = CREATES + (options.append === true ? APPENDS : WRITES + EMPTIES);
  const opened = (): Promise<i64> =>
    numberFrom(pathCall(OPEN, path).number(how).number(modeOf(options.mode)));
  let file: i64 = NONE;
  try {
    for await (const part of parts) {
      if (file === NONE) {
        file = await opened();
      }
      await numberFrom(fsCall(HANDLE_WRITE).number(file).number(NONE).bytes(partOfAny(part)));
    }
    if (file === NONE) {
      file = await opened();
    }
    if (options.sync === true) {
      await done(fsCall(HANDLE_SYNC).number(file));
    }
  } finally {
    if (file !== NONE) {
      endNow(fsCall(HANDLE_CLOSE).number(file));
    }
  }
}

/**
 * Writes a whole file, in place of what it had. The parts of a stream go to the file as they come. With `atomic` they are
 * kept in memory until the last one.
 * @example
 * ```ts
 * await using file = await tempFile();
 * await writeFile(file.path, new Uint8Array([104, 105]), { atomic: true });
 * console.log(await readText(file.path)); // hi
 * ```
 */
export async function writeFile(
  path: string | URL,
  data: Bytes | Uint8Array | string | ReadableStream<Uint8Array>,
  options: WriteOptions = {},
): Promise<void> {
  if (data instanceof ReadableStream) {
    if (options.atomic !== true) {
      await writeParts(checked(pathOf(path)), data, options);
      return;
    }
    await writeFile(path, await new Response(data).bytes(), options);
    return;
  }
  const call = pathCall(WRITE, pathOf(path))
    .number(modeOf(options.mode))
    .flag(options.append ?? false)
    .flag(options.atomic ?? false)
    .flag(options.sync ?? false)
    .bytes(partOfAny(dataOf(data)));
  await done(call);
}

/**
 * Writes a text as a whole file, in place of what it had.
 * @example
 * ```ts
 * await using file = await tempFile();
 * await writeText(file.path, "hello", { atomic: true });
 * console.log(await readText(file.path)); // hello
 * ```
 */
export async function writeText(
  path: string | URL,
  text: string,
  options: { atomic?: boolean } = {},
): Promise<void> {
  await writeFile(path, text, { atomic: options.atomic ?? false });
}

/**
 * Adds data at the end of a file, which is made when it is not there.
 * @example
 * ```ts
 * await using file = await tempFile();
 * await appendFile(file.path, "one\n");
 * await appendFile(file.path, "two\n");
 * console.log((await readText(file.path)).length); // 8
 * ```
 */
export async function appendFile(path: string | URL, data: Bytes | Uint8Array | string): Promise<
  void
> {
  await writeFile(path, data, { append: true });
}

/**
 * Whether there is something at a path.
 * @example
 * ```ts
 * console.log(await exists("/no/such/file")); // false
 * ```
 */
export async function exists(path: string | URL): Promise<boolean> {
  return (await numberFrom(pathCall(EXISTS, pathOf(path)))) !== 0;
}

/**
 * Makes a folder, and those above it with `recursive`.
 * @example
 * ```ts
 * await using folder = await tempDir();
 * await mkdir(`${folder.path}/a/b`, { recursive: true });
 * console.log(await exists(`${folder.path}/a/b`)); // true
 * ```
 */
export async function mkdir(
  path: string | URL,
  options: { recursive?: boolean; mode?: i32 } = {},
): Promise<void> {
  const call = pathCall(MAKE_FOLDER, pathOf(path)).flag(options.recursive ?? false);
  await done(call.number(modeOf(options.mode)));
}

/**
 * Deletes a file, or a folder and what is in it with `recursive`.
 * @example
 * ```ts
 * await using folder = await tempDir();
 * await mkdir(`${folder.path}/old`);
 * await remove(`${folder.path}/old`, { recursive: true });
 * console.log(await exists(`${folder.path}/old`)); // false
 * ```
 */
export async function remove(
  path: string | URL,
  options: { recursive?: boolean; force?: boolean } = {},
): Promise<void> {
  const call = pathCall(REMOVE, pathOf(path)).flag(options.recursive ?? false);
  await done(call.flag(options.force ?? false));
}

/**
 * Moves a file or a folder to another path.
 * @example
 * ```ts
 * await using folder = await tempDir();
 * await writeText(`${folder.path}/a.txt`, "hello");
 * await rename(`${folder.path}/a.txt`, `${folder.path}/b.txt`);
 * console.log(await exists(`${folder.path}/a.txt`)); // false
 * ```
 */
export async function rename(from: string | URL, to: string | URL): Promise<void> {
  const target = checked(pathOf(to));
  await done(pathCall(RENAME, pathOf(from)).text(target));
}

/**
 * Copies a file, or a folder with `recursive`.
 * @example
 * ```ts
 * await using folder = await tempDir();
 * await writeText(`${folder.path}/a.txt`, "hello");
 * await copy(`${folder.path}/a.txt`, `${folder.path}/b.txt`);
 * console.log(await readText(`${folder.path}/b.txt`)); // hello
 * ```
 */
export async function copy(
  from: string | URL,
  to: string | URL,
  options: { recursive?: boolean; overwrite?: boolean } = {},
): Promise<void> {
  const target = checked(pathOf(to));
  const call = pathCall(COPY, pathOf(from)).text(target).flag(options.recursive ?? false);
  await done(call.flag(options.overwrite ?? false));
}

/**
 * Makes a symbolic link at `path` that points to `target`.
 * @example
 * ```ts
 * await using folder = await tempDir();
 * await writeText(`${folder.path}/a.txt`, "hello");
 * await symlink("a.txt", `${folder.path}/link`);
 * console.log(await readText(`${folder.path}/link`)); // hello
 * ```
 */
export async function symlink(target: string, path: string | URL): Promise<void> {
  const link = checked(pathOf(path));
  await done(pathCall(MAKE_LINK, target).text(link));
}

/**
 * The path that a symbolic link points to.
 * @example
 * ```ts
 * await using folder = await tempDir();
 * await symlink("target.txt", `${folder.path}/link`);
 * console.log(await readLink(`${folder.path}/link`)); // target.txt
 * ```
 */
export async function readLink(path: string | URL): Promise<string> {
  return await textFrom(pathCall(READ_LINK, pathOf(path)));
}

/**
 * The absolute path of a file, without symbolic links.
 * @example
 * ```ts
 * await using folder = await tempDir();
 * const real = await realPath(folder.path);
 * console.log(real.startsWith("/")); // true
 * ```
 */
export async function realPath(path: string | URL): Promise<string> {
  return await textFrom(pathCall(REAL_PATH, pathOf(path)));
}

/**
 * Changes who may read, write and run a file.
 * @example
 * ```ts
 * await using file = await tempFile();
 * await chmod(file.path, 0o600);
 * ```
 */
export async function chmod(path: string | URL, mode: i32): Promise<void> {
  await done(pathCall(SET_MODE, pathOf(path)).number(modeOf(mode)));
}

/**
 * Changes the user and the group that own a file.
 * @example
 * ```ts
 * async function give(path: string, user: i32, group: i32): Promise<void> {
 *   await chown(path, user, group);
 * }
 * ```
 */
export async function chown(path: string | URL, uid: i32, gid: i32): Promise<void> {
  const call = pathCall(SET_OWNER, pathOf(path)).number(wrapped<i32, i64>(uid));
  await done(call.number(wrapped<i32, i64>(gid)));
}
