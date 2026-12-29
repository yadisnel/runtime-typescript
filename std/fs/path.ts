// `path` of `rt:fs` (031 FR-007): paths of POSIX, as the texts they are. Nothing here reads the file system.

import { workingFolder } from "./calls.ts";

const SLASH = 47;
const DOT = ".";
const PARENT = "..";
const FILE = "file:";

export const sep = "/";

function invalid(message: string, code: string): TypeError {
  const error = new TypeError(message);
  error.code = code;
  return error;
}

/** The names of a path, without `.` and with each `..` resolved. One with no name before it stays in a relative path. */
function names(path: string, isAbsolutePath: boolean): string[] {
  const kept: string[] = [];
  for (const name of path.split(sep)) {
    if (name === "" || name === DOT) {
      continue;
    }
    if (name !== PARENT) {
      kept.push(name);
    } else if (kept.length > 0 && kept[kept.length - 1] !== PARENT) {
      kept.pop();
    } else if (!isAbsolutePath) {
      kept.push(name);
    }
  }
  return kept;
}

export function isAbsolute(p: string): boolean {
  return p.startsWith(sep);
}

export function normalize(p: string): string {
  if (p === "") {
    return DOT;
  }
  const isRooted = isAbsolute(p);
  const end = p.endsWith(sep) ? sep : "";
  const path = names(p, isRooted).join(sep);
  if (isRooted) {
    return path === "" ? sep : `${sep}${path}${end}`;
  }
  return path === "" ? `${DOT}${end}` : `${path}${end}`;
}

export function join(...parts: string[]): string {
  return normalize(parts.filter((part) => part !== "").join(sep));
}

export function resolve(...parts: string[]): string {
  let path = "";
  for (let at = parts.length - 1; at >= 0 && !isAbsolute(path); at -= 1) {
    const part = parts[at];
    if (part !== undefined && part !== "") {
      path = path === "" ? part : `${part}${sep}${path}`;
    }
  }
  if (!isAbsolute(path)) {
    path = `${workingFolder()}${sep}${path}`;
  }
  return `${sep}${names(path, true).join(sep)}`;
}

/** Where the slashes at the end of a path start, from `least` on. */
function endOfNames(path: string, least: number): number {
  let end = path.length;
  while (end > least && path.charCodeAt(end - 1) === SLASH) {
    end -= 1;
  }
  return end;
}

/** The ends of the last name of a path; the same place twice when it has none. */
function lastName(path: string): [number, number] {
  const end = endOfNames(path, 0);
  return end === 0 ? [0, 0] : [path.lastIndexOf(sep, end - 1) + 1, end];
}

export function dirname(p: string): string {
  const slash = p.lastIndexOf(sep, endOfNames(p, 1) - 1);
  if (slash < 1) {
    return isAbsolute(p) ? sep : DOT;
  }
  // The root and a second slash are not one slash: POSIX leaves their meaning to the system.
  return slash === 1 && isAbsolute(p) ? "//" : p.slice(0, slash);
}

export function basename(p: string, ext: string = ""): string {
  const [start, end] = lastName(p);
  const base = p.slice(start, end);
  if (ext === "" || ext.length > p.length) {
    return base;
  }
  if (ext === p) {
    return "";
  }
  if (ext.length > base.length && ext.endsWith(base)) {
    // `path.posix` leaves the slashes of the end here.
    return p.slice(start);
  }
  return base !== ext && base.endsWith(ext) ? base.slice(0, base.length - ext.length) : base;
}

export function extname(p: string): string {
  const [start, end] = lastName(p);
  const base = p.slice(start, end);
  const dot = base.lastIndexOf(DOT);
  return dot <= 0 || base === PARENT ? "" : base.slice(dot);
}

export function relative(from: string, to: string): string {
  const start = names(resolve(from), true);
  const end = names(resolve(to), true);
  let shared = 0;
  while (shared < start.length && shared < end.length && start[shared] === end[shared]) {
    shared += 1;
  }
  const up = start.slice(shared).map(() => PARENT);
  return [...up, ...end.slice(shared)].join(sep);
}

/** The parts of a path. */
export interface ParsedPath {
  root: string;
  dir: string;
  base: string;
  ext: string;
  name: string;
}

export function parse(p: string): ParsedPath {
  const root = isAbsolute(p) ? sep : "";
  const [start, end] = lastName(p);
  const base = p.slice(start, end);
  const ext = extname(p);
  const dir = start > 1 ? p.slice(0, start - 1) : root;
  return { root, dir, base, ext, name: base.slice(0, base.length - ext.length) };
}

export function format(
  p: { root?: string; dir?: string; base?: string; name?: string; ext?: string },
): string {
  const { root = "", name = "", ext = "" } = p;
  const dir = p.dir === undefined || p.dir === "" ? root : p.dir;
  const ending = ext === "" || ext.startsWith(DOT) ? ext : `${DOT}${ext}`;
  const base = p.base === undefined || p.base === "" ? `${name}${ending}` : p.base;
  return dir === root ? `${dir}${base}` : `${dir}${sep}${base}`;
}

export function fromFileUrl(u: string | URL): string {
  const url = typeof u === "string" ? new URL(u) : u;
  if (url.protocol !== FILE) {
    throw invalid("The URL must be of scheme file", "ERR_INVALID_URL_SCHEME");
  }
  if (url.hostname !== "") {
    throw invalid("The host of a file URL must be empty", "ERR_INVALID_FILE_URL_HOST");
  }
  const { pathname } = url;
  if (pathname.toLowerCase().includes("%2f")) {
    throw invalid("The path of a file URL has an escaped slash", "ERR_INVALID_FILE_URL_PATH");
  }
  return decodeURIComponent(pathname);
}

export function toFileUrl(p: string): URL {
  const path = resolve(p);
  const url = new URL(`${FILE}//`);
  url.pathname = escaped(p.endsWith(sep) && path !== sep ? `${path}${sep}` : path);
  return url;
}

/** A path with the characters escaped that a URL would drop or read as something else. */
function escaped(path: string): string {
  return path
    .replaceAll("%", "%25")
    .replaceAll("\\", "%5C")
    .replaceAll("\n", "%0A")
    .replaceAll("\r", "%0D")
    .replaceAll("\t", "%09")
    .replaceAll("?", "%3F")
    .replaceAll("#", "%23");
}
