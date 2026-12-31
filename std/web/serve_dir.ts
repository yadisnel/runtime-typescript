// `serveDir` of `rt:http`: the files of a folder.
import { readDir } from "../fs/dir.ts";
import { escapeHtml } from "../text/html.ts";
import type { Ctx } from "./context.ts";
import { FsError } from "./fs_error.ts";
import { HttpError } from "./http_error.ts";
import { segmentsOf } from "./router.ts";

const NOT_FOUND = 404;
const NOT_ALLOWED = 405;
const METHODS = ["GET", "HEAD"];
/** The errors of a path that has no file for the client. */
const ABSENT = ["ENOENT", "ENOTDIR", "EACCES", "ELOOP", "ENAMETOOLONG"];
const IS_A_FOLDER = "EISDIR";
const FOREVER = "public, max-age=31536000, immutable";
const ASK_EACH_TIME = "no-cache";

/** How the files of a folder are served. */
export interface ServeDirOptions {
  /** The file that a folder gives: `index.html` by default. */
  index?: string;
  /** Whether the file at a path never changes. */
  immutable?: boolean;
  /** Whether a folder without its index gives a page with the names of what it has. */
  listing?: boolean;
}

/** Whether a segment of a path leads out of its folder or to a hidden name. */
function isRefused(segment: string): boolean {
  return segment === "" || segment.startsWith(".") || /[/\\\0]/.test(segment);
}

/** The file at `path`, or nothing when there is none that the client may read. A folder is an error. */
async function fileAt(ctx: Ctx, path: string): Promise<Response | undefined> {
  try {
    return await ctx.file(path);
  } catch (error) {
    if (error instanceof FsError && ABSENT.includes(error.code)) {
      return undefined;
    }
    throw error;
  }
}

/** A page with the names of the folder at `path`, whose address is the one of the request. */
async function listed(ctx: Ctx, path: string): Promise<Response> {
  const names: string[] = [];
  for await (const { name, kind } of readDir(path)) {
    if (!isRefused(name)) {
      names.push(kind === "dir" ? `${name}/` : name);
    }
  }
  const { pathname } = ctx.url;
  const base = pathname.endsWith("/") ? pathname : `${pathname}/`;
  const items = names.toSorted().map((name) => {
    const end = name.endsWith("/") ? "/" : "";
    const address = `${base}${encodeURIComponent(name.slice(0, name.length - end.length))}${end}`;
    return `<li><a href="${escapeHtml(address)}">${escapeHtml(name)}</a></li>\n`;
  });
  const title = escapeHtml(pathname);
  return ctx.html(
    `<!doctype html>\n<meta charset="utf-8">\n<title>${title}</title>\n<h1>${title}</h1>\n<ul>\n${items.join("")}</ul>\n`,
  );
}

/**
 * Gives the files of `dir`: that of the parameter `[...name]` of the route, which is `*name` in a pattern, or that of the
 * path of the URL.
 * @example
 * ```ts
 * export const GET = serveDir("public", { immutable: true });
 * ```
 */
export function serveDir(
  dir: string,
  { index = "index.html", immutable = false, listing = false }: ServeDirOptions = {},
): (ctx: Ctx) => Promise<Response> {
  async function found(ctx: Ctx, path: string): Promise<Response | undefined> {
    try {
      return await fileAt(ctx, path);
    } catch (error) {
      if (!(error instanceof FsError && error.code === IS_A_FOLDER)) {
        throw error;
      }
    }
    const own = await fileAt(ctx, `${path}/${index}`);
    return own === undefined && listing ? await listed(ctx, path) : own;
  }

  return async (ctx) => {
    if (!METHODS.includes(ctx.method)) {
      const allow = METHODS.join(", ");
      const message = `The method ${ctx.method} is not one of ${allow}`;
      throw new HttpError(NOT_ALLOWED, message, { headers: [["allow", allow]] });
    }
    const segments = ctx.rest$ ?? segmentsOf(ctx.url.pathname);
    // The address of a folder may end in a slash, which is an empty segment.
    const names = segments.at(-1) === "" ? segments.slice(0, -1) : segments;
    const path = [dir, ...segments].join("/");
    const response = names.some(isRefused) ? undefined : await found(ctx, path);
    if (response === undefined) {
      throw new HttpError(NOT_FOUND, "Not Found");
    }
    response.headers.set("cache-control", immutable ? FOREVER : ASK_EACH_TIME);
    return response;
  };
}
