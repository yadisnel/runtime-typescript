// The names of a folder and what happens to them.

import {
  answered,
  endNow,
  fsCall,
  numberFrom,
  pathCall,
  WALK,
  WALK_END,
  WALK_NEXT,
  WATCH,
  WATCH_END,
  WATCH_NEXT,
} from "./calls.ts";
import { pathOf } from "./file.ts";
import { FILE_KINDS, type FileKind } from "./info.ts";
import { numberOf, wholeOf } from "./native.ts";

/** A file or a folder inside another folder. */
export interface DirEntry {
  name: string;
  path: string;
  kind: FileKind;
}

type WatchKind = "create" | "modify" | "remove" | "rename" | "overflow";

/** A change in a folder that `watch` looks at. `from` is the old path of what has a new one. */
export interface WatchEvent {
  kind: WatchKind;
  path: string;
  from?: string;
}

/** In the order of the integers of `crates/rt-std-fs/src/calls.rs`. */
const WATCH_KINDS: readonly WatchKind[] = ["create", "modify", "remove", "rename", "overflow"];

/** The next names of a walk, none at its end. */
async function nextEntries(walk: i64): Promise<DirEntry[]> {
  const call = await answered(fsCall(WALK_NEXT).number(walk));
  const texts = call.texts();
  const entries: DirEntry[] = [];
  for (let at = 0; at + 1 < texts.length; at += 2) {
    const kind = FILE_KINDS[numberOf(call.numberAt(wholeOf(entries.length)))] ?? "other";
    entries.push({ name: texts[at] ?? "", path: texts[at + 1] ?? "", kind });
  }
  call.end();
  return entries;
}

/**
 * The entries of a folder, one by one.
 * @example
 * ```ts
 * await using folder = await tempDir();
 * await writeText(`${folder.path}/notes.txt`, "hello");
 * for await (const entry of readDir(folder.path)) {
 *   console.log(entry.name);
 * }
 * ```
 */
export async function* readDir(
  path: string | URL,
  options: { recursive?: boolean } = {},
): AsyncGenerator<DirEntry, void, unknown> {
  const walk = await numberFrom(pathCall(WALK, pathOf(path)).flag(options.recursive ?? false));
  try {
    let entries = await nextEntries(walk);
    while (entries.length > 0) {
      yield* entries;
      entries = await nextEntries(walk);
    }
  } finally {
    endNow(fsCall(WALK_END).number(walk));
  }
}

/** The next event of a watch, or nothing when what it watched is gone. */
async function nextEvent(watch: i64, signal?: AbortSignal): Promise<WatchEvent | undefined> {
  const call = await answered(fsCall(WATCH_NEXT).number(watch), signal);
  const texts = call.texts();
  const kind = WATCH_KINDS[numberOf(call.numberAt(0))] ?? "overflow";
  call.end();
  const path = texts[0];
  if (path === undefined) {
    return undefined;
  }
  const from = texts[1] ?? "";
  return from === "" ? { kind, path } : { kind, path, from };
}

/**
 * What changes in a file or a folder, until you leave the loop. When `signal` is aborted, the loop throws its reason.
 * @example
 * ```ts
 * async function follow(folder: string): Promise<void> {
 *   for await (const change of watch(folder, { recursive: true })) {
 *     console.log(change.path);
 *   }
 * }
 * ```
 */
export async function* watch(
  path: string | URL,
  options: { recursive?: boolean; signal?: AbortSignal } = {},
): AsyncGenerator<WatchEvent, void, unknown> {
  const { recursive = false, signal } = options;
  const id = await numberFrom(pathCall(WATCH, pathOf(path)).flag(recursive), signal);
  try {
    let event = await nextEvent(id, signal);
    while (event !== undefined) {
      yield event;
      event = await nextEvent(id, signal);
    }
  } finally {
    endNow(fsCall(WATCH_END).number(id));
  }
}
