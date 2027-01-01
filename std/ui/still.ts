// The pages that the build makes: what the module of the application, which the compiler writes,
// calls for each `.tsx` route with `prerender` or `revalidate`. The build makes the first copy, and each core the others.
// @internal

import { TaskLocal } from "../core/task_local.ts";
import { elementAt, retyped } from "../lang/native.ts";
import { i64 } from "../num/convert.ts";
import { monotonicNanos } from "../time/clock.ts";
import type { Ctx } from "../web/context.ts";
import { drafts, pieces } from "../web/drafts.ts";
import { Response as Answer } from "../web/response.ts";
import { currentPage, type NewPage, replacePage, type StillPage } from "../web/still_calls.ts";
import { errorOf } from "./html.ts";
import {
  BUILD_MARK,
  type Draw,
  HOLES,
  LIFE,
  made,
  NEVER,
  nanosOf,
  type Open,
  type Period,
  TAGS,
} from "./still_page.ts";

export { segment, segments } from "./still_page.ts";

const CACHE_CONTROL = "cache-control";
/** A browser asks each time, and a page that has not changed has no body. */
const ASKING = "max-age=0, must-revalidate";
/** The seconds that a cache may give a page without an end while it asks for another one: a year. */
const YEAR: i64 = 31_536_000;
const SECOND: i64 = 1_000_000_000;

const making = new TaskLocal<boolean>();
drafts.isStill = (): boolean => making.value === true;

/** The address of the page of `pattern` with `values`, after the site or, as `//host/path`, in a host of its own. */
function addressOf(pattern: string, values: readonly string[]): string {
  const start = pattern.startsWith("//") ? pattern.indexOf("/", 2) : 0;
  let next = 0;
  const parts = pattern.slice(start).split("/").flatMap((part) => {
    if (part.startsWith("*")) {
      return values.slice(next).map((value) => encodeURIComponent(value));
    }
    if (!part.startsWith(":")) {
      return [part];
    }
    next += 1;
    return [encodeURIComponent(elementAt(values, next - 1))];
  });
  return pattern.slice(0, start) + parts.join("/");
}

/** What `start` has made, and why it could not. */
let result: string | undefined;
let failure: Error | undefined;

/** Makes the pages of `pattern` for the values that `paths` gives, with holes when `open` gives them. */
export async function startWith(
  site: string,
  pattern: string,
  period: Period | null,
  paths: () => Promise<string[][]>,
  draw: Draw,
  open: Open,
): Promise<void> {
  result = undefined;
  failure = undefined;
  drafts.mark = BUILD_MARK;
  try {
    if (period !== null) {
      nanosOf(period);
    }
    const page = async (values: readonly string[]): Promise<NewPage> => {
      const place: [string, string, string] = [site, addressOf(pattern, values), BUILD_MARK];
      const { page: one } = await making.run(true, () => made(place, values, draw, open));
      return one;
    };
    result = JSON.stringify(await Promise.all((await paths()).map(page)));
  } catch (thrown) {
    failure = errorOf(thrown);
  }
}

/** The same for whole pages. The build calls it, and then `taken`. */
export async function start(
  site: string,
  pattern: string,
  period: Period | null,
  paths: () => Promise<string[][]>,
  draw: Draw,
): Promise<void> {
  await startWith(site, pattern, period, paths, draw, null);
}

/** The pages of the last `start`, in JSON. */
export function taken(): string {
  if (failure !== undefined) {
    throw failure;
  }
  if (result === undefined) {
    throw new Error("The page waits for something that never comes in a build");
  }
  return result;
}

/** What `texts`, the names and the values of the headers of a page, have for `name`. */
function textOf(texts: readonly string[], name: string): string | undefined {
  const at = texts.indexOf(name);
  return at < 0 ? undefined : texts[at + 1];
}

/** What this core knows of a page that it serves. */
class Copy {
  tags: ReadonlySet<string> = new Set();
  /** The step of the core at which it began to be made: one of the build is before all. */
  begun: i64 = 0;
  /** The time of the clock from which it is made again, and the one from which nobody gets it. */
  next: i64 = NEVER;
  last: i64 = NEVER;
  /** The nanoseconds after which it is made again and after which nobody gets it. */
  revalidate: i64 = NEVER;
  expire: i64 = NEVER;
  isRenewing = false;

  /** Its tags changed: it is made again at the next request, and nobody gets it after `last`. */
  age(now: i64, last: i64): void {
    this.next = now;
    this.last = last < this.last ? last : this.last;
  }

  /** Takes what `texts`, the headers of the page, say of its pieces. */
  read(texts: readonly string[], period: Period | null): void {
    const tags = textOf(texts, TAGS)?.split(" ") ?? [];
    this.tags = new Set(tags.map((tag) => decodeURIComponent(tag)));
    const [revalidate, expire] = textOf(texts, LIFE)?.split(" ") ?? [];
    if (period !== null) {
      this.revalidate = nanosOf(period);
    } else {
      this.revalidate = revalidate === undefined ? NEVER : i64.parse(revalidate);
    }
    this.expire = period !== null || expire === undefined ? NEVER : i64.parse(expire);
  }
}

const copies = new Map<string, Copy>();

/** What this core knows of the page `page` of `address`, which the build made if the core has not. */
function copyOf(address: string, page: StillPage, period: Period | null, now: i64): Copy {
  const known = copies.get(address);
  if (known !== undefined) {
    return known;
  }
  const copy = new Copy();
  copy.read(page.headers, period);
  // The build may be old, and nobody told this process of what changed before it began.
  copy.next = copy.revalidate === NEVER && copy.tags.size === 0 ? NEVER : now;
  copy.last = pieces.lastOf?.(copy.tags) ?? NEVER;
  copies.set(address, copy);
  pieces.watch?.(copy);
  return copy;
}

/** How a page is made: its site and its address, its values, its period and what renders it. */
interface Recipe {
  readonly site: string;
  readonly address: string;
  readonly values: readonly string[];
  readonly period: Period | null;
  readonly draw: Draw;
  readonly open: Open;
}

/** Makes the page again and serves it from then on. Until then, and when it fails, the core serves the one that it has. */
async function renewed(ctx: Ctx, copy: Copy, recipe: Recipe): Promise<void> {
  const { site, address, values, period, draw, open } = recipe;
  const mark = crypto.randomUUID();
  const begun = pieces.step?.() ?? 0;
  const since = monotonicNanos();
  copy.isRenewing = true;
  try {
    const { page, isOld } = await making.run(true, () =>
      made([site, address, mark], values, draw, open));
    await replacePage(ctx.served$, page, mark);
    pieces.leave?.(copy);
    copy.read(page.headers, period);
    pieces.watch?.(copy);
    copy.begun = begun;
    copy.last = copy.expire === NEVER ? NEVER : since + copy.expire;
    copy.next = copy.revalidate === NEVER ? NEVER : since + copy.revalidate;
    if (isOld) {
      // Something changed meanwhile, and the page may have what was there before.
      copy.next = since;
    }
  } catch (error) {
    // A page that cannot be made is not tried at each request.
    copy.next = since + (copy.revalidate === NEVER ? SECOND : copy.revalidate);
    throw error;
  } finally {
    copy.isRenewing = false;
  }
}

/** A page that the core has. */
class KeptPage {
  readonly address: string;
  readonly #page: StillPage;
  readonly #copy: Copy;

  constructor(address: string, page: StillPage, copy: Copy) {
    this.address = address;
    this.#page = page;
    this.#copy = copy;
  }

  get body(): StillPage["body"] {
    return this.#page.body;
  }

  /** The holes of its shell; nothing for a whole page. */
  get holes(): string | undefined {
    return textOf(this.#page.headers, HOLES);
  }

  /** The headers of its answer. */
  headers(): Headers {
    const headers = new Headers();
    const texts = this.#page.headers;
    for (let place = 0; place + 1 < texts.length; place += 2) {
      const name = elementAt(texts, place);
      if (!name.startsWith(":")) {
        headers.append(name, elementAt(texts, place + 1));
      }
    }
    return headers;
  }

  /** What the caches between the server and the browser may do with it. */
  get cacheControl(): string {
    const { revalidate, expire } = this.#copy;
    if (revalidate === NEVER) {
      return ASKING;
    }
    const rest = expire === NEVER ? YEAR : (expire - revalidate) / SECOND;
    return `public, max-age=0, s-maxage=${revalidate / SECOND}, stale-while-revalidate=${rest}`;
  }
}

/**
 * The page of `pattern` that the core has for `values`, which `draw` renders again behind the answers when it is old, once
 * in each `period` at most. Nothing when the request has to have one of its own, as for an editor or for a browser that has
 * the layouts on the screen and takes what they have inside.
 */
export function keptPage(
  ctx: Ctx,
  [site, pattern]: readonly [string, string],
  values: readonly string[],
  period: Period | null,
  draw: Draw,
  open: Open,
): KeptPage | undefined {
  const address = addressOf(pattern, values);
  const isOwn = ctx.segments$.length > 0 || drafts.isOn?.() === true;
  const page = isOwn ? undefined : currentPage(ctx.served$, address);
  if (page === undefined) {
    return undefined;
  }
  const now = monotonicNanos();
  const copy = copyOf(address, page, period, now);
  const isOver = now >= copy.last || pieces.isBefore?.(copy.begun) === true;
  if ((isOver || now >= copy.next) && !copy.isRenewing) {
    ctx.waitUntil(renewed(ctx, copy, { site, address, values, period, draw, open }));
  }
  return isOver ? undefined : new KeptPage(address, page, copy);
}

/** The answer with all of `page`. */
export function wholeAnswer(ctx: Ctx, page: KeptPage): Response {
  const response = new Response(null, { headers: page.headers() });
  retyped<Response, Answer>(response).body$ = page.body;
  ctx.default$(CACHE_CONTROL, page.cacheControl);
  return response;
}

/** The answer with the page of `pattern`. One that nobody has made, as every one in `rt dev`, is of the request. */
export async function still(
  ctx: Ctx,
  site: string,
  pattern: string,
  values: readonly string[],
  period: Period | null,
  draw: Draw,
): Promise<Response> {
  const page = keptPage(ctx, [site, pattern], values, period, draw, null);
  return page === undefined ? await draw(ctx, values) : wholeAnswer(ctx, page);
}
