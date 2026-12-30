// `rt:fs` (031): files, folders and paths.

export { type DirEntry, readDir, watch, type WatchEvent } from "./dir.ts";
export { FsError } from "./errors.ts";
export {
  appendFile,
  chmod,
  chown,
  copy,
  exists,
  mkdir,
  readFile,
  readJson,
  readLink,
  readText,
  realPath,
  remove,
  rename,
  symlink,
  writeFile,
  writeText,
} from "./file.ts";
export { FileHandle, open } from "./handle.ts";
export { type FileInfo, lstat, stat, utimes } from "./info.ts";
export * as path from "./path.ts";
export { type TempDir, tempDir, type TempFile, tempFile } from "./temp.ts";
