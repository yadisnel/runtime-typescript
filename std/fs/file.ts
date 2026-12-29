// Whole files and their names (031 FR-001 to FR-003).

import { Bytes, bytesOver, partOfAny } from "../bytes/bytes.ts";
import type { Call } from "../lang/calls.ts";
import {
  answered,
  checked,
  COPY,
  done,
  EXISTS,
  MAKE_FOLDER,
  MAKE_LINK,
  NONE,
  numberFrom,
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
} from "./calls.ts";
import { wrapped } from "./native.ts";
import { fromFileUrl } from "./path.ts";

const BYTE_ORDER_MARK = "\ufeff";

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

export async function readFile(path: string | URL, options: { signal?: AbortSignal } = {}): Promise<
  Bytes,
> {
  return await bytesFrom(pathCall(READ, pathOf(path)), options.signal);
}

export async function readText(path: string | URL): Promise<string> {
  const text = (await readFile(path)).toText();
  return text.startsWith(BYTE_ORDER_MARK) ? text.slice(1) : text;
}

export async function writeFile(
  path: string | URL,
  data: Bytes | Uint8Array | string,
  options: WriteOptions = {},
): Promise<void> {
  const call = pathCall(WRITE, pathOf(path))
    .number(modeOf(options.mode))
    .flag(options.append ?? false)
    .flag(options.atomic ?? false)
    .flag(options.sync ?? false)
    .bytes(partOfAny(dataOf(data)));
  await done(call);
}

export async function writeText(
  path: string | URL,
  text: string,
  options: { atomic?: boolean } = {},
): Promise<void> {
  await writeFile(path, text, { atomic: options.atomic ?? false });
}

export async function appendFile(path: string | URL, data: Bytes | Uint8Array | string): Promise<
  void,
> {
  await writeFile(path, data, { append: true });
}

export async function exists(path: string | URL): Promise<boolean> {
  return (await numberFrom(pathCall(EXISTS, pathOf(path)))) !== 0;
}

export async function mkdir(
  path: string | URL,
  options: { recursive?: boolean; mode?: i32 } = {},
): Promise<void> {
  const call = pathCall(MAKE_FOLDER, pathOf(path)).flag(options.recursive ?? false);
  await done(call.number(modeOf(options.mode)));
}

export async function remove(
  path: string | URL,
  options: { recursive?: boolean; force?: boolean } = {},
): Promise<void> {
  const call = pathCall(REMOVE, pathOf(path)).flag(options.recursive ?? false);
  await done(call.flag(options.force ?? false));
}

export async function rename(from: string | URL, to: string | URL): Promise<void> {
  const target = checked(pathOf(to));
  await done(pathCall(RENAME, pathOf(from)).text(target));
}

export async function copy(
  from: string | URL,
  to: string | URL,
  options: { recursive?: boolean; overwrite?: boolean } = {},
): Promise<void> {
  const target = checked(pathOf(to));
  const call = pathCall(COPY, pathOf(from)).text(target).flag(options.recursive ?? false);
  await done(call.flag(options.overwrite ?? false));
}

export async function symlink(target: string, path: string | URL): Promise<void> {
  const link = checked(pathOf(path));
  await done(pathCall(MAKE_LINK, target).text(link));
}

export async function readLink(path: string | URL): Promise<string> {
  return await textFrom(pathCall(READ_LINK, pathOf(path)));
}

export async function realPath(path: string | URL): Promise<string> {
  return await textFrom(pathCall(REAL_PATH, pathOf(path)));
}

export async function chmod(path: string | URL, mode: i32): Promise<void> {
  await done(pathCall(SET_MODE, pathOf(path)).number(modeOf(mode)));
}

export async function chown(path: string | URL, uid: i32, gid: i32): Promise<void> {
  const call = pathCall(SET_OWNER, pathOf(path)).number(wrapped<i32, i64>(uid));
  await done(call.number(wrapped<i32, i64>(gid)));
}
