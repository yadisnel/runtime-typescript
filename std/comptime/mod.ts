import { comptimeRead } from "./native.ts";

// `rt:comptime` (015): what a closure of `comptime` can read during the build. The paths start at the folder of the
// `rt.toml` of the code that has the call, and its `[comptime] read` declares them.

const TEXT = 0;
const NAMES = 1;
const BYTES = 2;

/**
 * The text of a file.
 * @example
 * ```ts
 * const NAME = comptime(() => readText("rt.toml").includes("name"));
 * console.log(NAME);
 * ```
 */
export function readText(path: string): string {
  return comptimeRead(path, TEXT);
}

/**
 * The bytes of a file.
 * @example
 * ```ts
 * const size = comptime(() => readBytes("rt.toml").length);
 * console.log(size > 0);
 * ```
 */
export function readBytes(path: string): Uint8Array {
  return Uint8Array.fromBase64(comptimeRead(path, BYTES));
}

/**
 * The names in a folder, in the order of their bytes.
 * @example
 * ```ts
 * const HAS_MANIFEST = comptime(() => readDir(".").includes("rt.toml"));
 * console.log(HAS_MANIFEST);
 * ```
 */
export function readDir(path: string): string[] {
  const names = comptimeRead(path, NAMES);
  return names === "" ? [] : names.split("/");
}
