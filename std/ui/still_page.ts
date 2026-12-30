// How a page that is of no request is made, in the build and in each core.
import { Duration } from "../time/duration.ts";
import { Ctx } from "../web/context.ts";
import { type Gathered, pieces } from "../web/drafts.ts";
import type { NewPage } from "../web/still_calls.ts";
import type { Holes } from "./holes.ts";

const OK = 200;
/** The nanoseconds of what never ends. */
export const NEVER: i64 = 9_223_372_036_854_775_807;
/** The nonce of the renderer in a build, whose content is all of the project. `rt build` has the same one. */
export const BUILD_MARK = "rt-build";
/** Where a page is when the project does not say the address of its site. Nobody has this name (RFC 2606). */
const NO_SITE = "https://site.invalid";
/** What a page says of itself beside its headers: the holes of its shell, its tags, and the times of its pieces. */
export const HOLES = ":holes";
export const TAGS = ":tags";
export const LIFE = ":life";

/** Renders a page for a request, or for none, with the texts of its parameters. */
export type Draw = (ctx: Ctx, values: readonly string[]) => Promise<Response>;

/** The value of `revalidate`. */
export type Period = string | Duration;

/** What makes the holes of a page with a shell; nothing for a whole page. */
export type Open = (() => Holes) | null;

/** The text of a parameter that `paths` gives. */
export function segment<T extends string | number | i64 | boolean>(value: T): string {
  const text = `${value}`;
  if (text === "") {
    throw new TypeError("A parameter that `paths` gives is empty, and no address has it");
  }
  return text;
}

/** Those of a `[...name]`. */
export function segments(values: readonly string[]): string[] {
  return values.map((value) => segment(value));
}

function urlOf(site: string, address: string): string {
  if (site !== "" && !/^https?:\/\//.test(site)) {
    throw new Error(`\`build.site\` is no address such as "https://shop.example": ${site}`);
  }
  return address.startsWith("//")
    ? `https:${address}`
    : new URL(site === "" ? NO_SITE : site).origin + address;
}

/** The nanoseconds of `period`. */
export function nanosOf(period: Period): i64 {
  const { totalNanos } = typeof period === "string" ? Duration.parse(period) : period;
  if (totalNanos <= 0) {
    const error = new RangeError("The time of `revalidate` is longer than zero");
    error.code = "ERR_OUT_OF_RANGE";
    throw error;
  }
  return totalNanos;
}

/** What a page of the cached results `of` says of them, with the headers by which a CDN takes it out. */
function headersOf({ tags, revalidate, expire }: Gathered<Response>): string[] {
  const written = tags.map((tag) => encodeURIComponent(tag));
  const all = tags.length === 0
    ? []
    : [TAGS, written.join(" "), "surrogate-key", written.join(" "), "cache-tag", written.join(",")];
  return revalidate === NEVER ? all : [...all, LIFE, `${revalidate} ${expire}`];
}

async function gathered(make: () => Promise<Response>): Promise<Gathered<Response>> {
  return await pieces.gather?.(make) ??
    { value: await make(), tags: [], revalidate: NEVER, expire: NEVER, isOld: false };
}

/** A page, and whether something of it changed while it was made. */
interface Made {
  readonly page: NewPage;
  readonly isOld: boolean;
}

/** The page at `address`, rendered for no request. `mark` is the nonce of what the renderer writes in it. */
export async function made(
  [site, address, mark]: readonly [string, string, string],
  values: readonly string[],
  draw: Draw,
  open: Open,
): Promise<Made> {
  const holes = open === null ? null : open();
  const ctx = Ctx.still$(urlOf(site, address), mark, holes);
  const all = await gathered(() => draw(ctx, values));
  const { value: response, isOld } = all;
  const { failure } = ctx.served$;
  if (failure !== undefined) {
    throw failure;
  }
  if (response.status !== OK) {
    throw new Error(
      `The page \`${address}\` answers with ${response.status}, and only a 200 is kept`,
    );
  }
  const ofHoles = holes === null || holes.isEmpty ? [] : [HOLES, holes.text()];
  const headers = [...[...ctx.answered(response)].flat(), ...headersOf(all), ...ofHoles];
  const html = await response.text();
  if (html.includes(NO_SITE)) {
    throw new Error(
      `The page \`${address}\` has its whole address, and \`rt.toml\` has no \`build.site\``,
    );
  }
  return { page: { address, headers, html }, isOld };
}
