// `imageRoute`: the images of a bucket in the size and the format of who asks.

import type { Bytes } from "../bytes/bytes.ts";
import { shared } from "../core/as_core.ts";
import { sha256 } from "../crypto/hash.ts";
import { readDir } from "../fs/dir.ts";
import { FsError } from "../fs/errors.ts";
import { mkdir, remove, writeFile } from "../fs/file.ts";
import { Duration } from "../time/duration.ts";
import { Instant } from "../time/instant.ts";
import type { Ctx } from "../web/context.ts";
import { HttpError } from "../web/http_error.ts";
import type { Bucket } from "./bucket.ts";
import { StorageError } from "./errors.ts";
import { type Format, probe, transform } from "./image.ts";
import { type ImageSource, sourceOf } from "./image_source.ts";

const BAD_REQUEST = 400;
const NOT_FOUND = 404;
const NOT_ALLOWED = 405;
const CONTENT_TOO_LARGE = 413;
const UNSUPPORTED = 415;
const FOREVER = "public, max-age=31536000, immutable";
const WIDTHS: readonly i32[] = [
  16, 32, 48, 64, 96, 128, 200, 256, 384, 640, 750, 828, 1080, 1200, 1920, 2048, 3840,
];
const FORMATS: readonly ("avif" | "webp" | "jpeg")[] = ["avif", "webp"];
/** The formats of who takes none of those: every browser reads them. */
const USUAL: readonly Format[] = ["jpeg", "png"];
const CACHE = ".rt/cache/images";
const MAX_SOURCE: i64 = 33554432;
/** How long the tag of an image is taken as it was. */
const FRESH: Duration = Duration.minutes(1);
/** How many tags a core remembers. */
const MAX_TAGS = 10000;
/** The answers to the errors that are of the image or of the client. */
const STATUS = new Map<string, i32>([
  ["ERR_IMAGE_INPUT", UNSUPPORTED],
  ["ERR_IMAGE_TOO_LARGE", CONTENT_TOO_LARGE],
  ["ERR_STORAGE_KEY", BAD_REQUEST],
]);

/** Which images a route of images makes, and where it keeps them. */
export interface ImageRouteOptions {
  source: Bucket;
  /** The widths that a request may ask for. */
  widths?: i32[];
  /** The formats to choose from, the best one first. */
  formats?: ("avif" | "webp" | "jpeg")[];
  /** The folder of the images that are made. */
  cacheDir?: string;
  /** The largest file of an image. */
  maxBytes?: i64;
  /** The hosts, or the starts of the addresses, of the images that are in no bucket. */
  allowRemote?: string[];
}

interface Known {
  tag: string;
  asked: Instant;
}

/** The value of a parameter that has to be once. */
function parameter(ctx: Ctx, name: string): string {
  const [value = "", ...others] = ctx.url.searchParams.getAll(name);
  if (value === "" || others.length > 0) {
    throw new HttpError(BAD_REQUEST, `The parameter ${name} goes once`);
  }
  return value;
}

/** Whether `accept` takes a format. A format that is new has to be there with its name. */
function takes(accept: string, format: Format): boolean {
  const names = format === "jpeg" ? ["image/jpeg", "image/*", "*/*"] : [`image/${format}`];
  return accept.split(",").some((one) => {
    const [name = "", ...parameters] = one.split(";").map((part) => part.trim().toLowerCase());
    return names.includes(name) && !parameters.some((part) => /^q=0(\.0*)?$/.test(part));
  });
}

function hashOf(text: string): string {
  return sha256(text).toHex();
}

/** The images of one route in this core. */
class Images {
  readonly #options: ImageRouteOptions;
  readonly #widths: readonly i32[];
  readonly #known = new Map<string, Known>();
  /** The images that are being made, by their files. */
  readonly #making = new Map<string, Promise<Made>>();

  constructor(options: ImageRouteOptions) {
    this.#options = options;
    this.#widths = options.widths ?? WIDTHS;
  }

  async answer(ctx: Ctx): Promise<Response> {
    const src = parameter(ctx, "src");
    const asked = parameter(ctx, "w");
    const width = this.#widths.find((one) => `${one}` === asked);
    if (width === undefined) {
      throw new HttpError(BAD_REQUEST, `The width is not one of ${this.#widths.join(", ")}`);
    }
    const { source: bucket, allowRemote = [], maxBytes = MAX_SOURCE } = this.#options;
    const source = sourceOf(src, bucket, allowRemote, maxBytes);
    const place = `${this.#options.cacheDir ?? CACHE}/${hashOf(src)}`;
    const tag = hashOf(await this.#tagOf(src, source, place));
    const accept = ctx.req.headers.get("accept") ?? "";
    const format = (this.#options.formats ?? FORMATS).find((one) => takes(accept, one));
    const path = `${place}/${tag}/${width}`;
    return await cached(ctx, path, format === undefined ? USUAL : [format]) ??
      await this.#made(ctx, path, { source, place, tag, width, format });
  }

  /** The tag of an image, which its source says again when a while went by. The files of one that is gone go too. */
  async #tagOf(src: string, source: ImageSource, place: string): Promise<string> {
    const known = this.#known.get(src);
    const now = Instant.now();
    if (known !== undefined && now.since(known.asked).totalNanos < FRESH.totalNanos) {
      return known.tag;
    }
    const tag = await source.tag();
    this.#known.delete(src);
    if (tag === null) {
      await remove(place, { recursive: true, force: true });
      throw missing();
    }
    const [oldest] = this.#known.keys();
    if (this.#known.size >= MAX_TAGS && oldest !== undefined) {
      this.#known.delete(oldest);
    }
    this.#known.set(src, { tag, asked: now });
    return tag;
  }

  /** Makes an image once, though several requests ask for it at the same time. */
  async #made(ctx: Ctx, path: string, wanted: Wanted): Promise<Response> {
    const name = `${path}.${wanted.format ?? ""}`;
    let making = this.#making.get(name);
    if (making === undefined) {
      making = shared(() => make(path, wanted).finally(() => this.#making.delete(name)));
      this.#making.set(name, making);
    }
    const { file, format } = await making;
    return new Response(file.toUint8Array(), { headers: headersOf(format) });
  }
}

interface Wanted {
  source: ImageSource;
  /** The folder of the image, which has one for each of its tags. */
  place: string;
  /** The name of the folder of its tag. */
  tag: string;
  width: i32;
  /** Nothing for the one of the image, or the nearest one that every browser reads. */
  format: Format | undefined;
}

interface Made {
  file: Bytes;
  format: Format;
}

function missing(): HttpError {
  return new HttpError(NOT_FOUND, "Not Found");
}

function headersOf(format: Format): [string, string][] {
  return [
    ["content-type", `image/${format}`],
    ["cache-control", FOREVER],
    ["vary", "Accept"],
    ["x-content-type-options", "nosniff"],
  ];
}

/** The image that is in the folder already, in the first of `formats` that is there. */
async function cached(ctx: Ctx, path: string, formats: readonly Format[]): Promise<
  Response | undefined
> {
  for (const format of formats) {
    try {
      const response = await ctx.file(`${path}.${format}`);
      for (const [name, value] of headersOf(format)) {
        response.headers.set(name, value);
      }
      return response;
    } catch (error) {
      if (!(error instanceof FsError && error.code === "ENOENT")) {
        throw error;
      }
    }
  }
  return undefined;
}

/** Leaves an image in the folder of its tag, and takes away those of the tags of before, which nobody asks for. */
async function keep(place: string, tag: string, path: string, file: Bytes): Promise<void> {
  try {
    await mkdir(`${place}/${tag}`, { recursive: true });
    await writeFile(path, file, { atomic: true });
    for await (const one of readDir(place)) {
      if (one.name !== tag) {
        await remove(one.path, { recursive: true, force: true });
      }
    }
  } catch (error) {
    // Another core knows a newer tag, or that the image is gone, and took the folder away. The file is good all the same.
    if (!(error instanceof FsError && error.code === "ENOENT")) {
      throw error;
    }
  }
}

/** Makes an image no wider than its source, and leaves it in the folder. */
async function make(path: string, { source, place, tag, width, format }: Wanted): Promise<Made> {
  const input = await source.read();
  if (input === null) {
    throw missing();
  }
  const found = probe(input);
  if (found === null) {
    throw new HttpError(UNSUPPORTED, "The file is no image");
  }
  const usual: Format = found.format === "jpeg" ? "jpeg" : "png";
  const chosen = format ?? usual;
  const file = await transform(input, {
    width: width < found.width ? width : found.width,
    format: chosen,
  });
  await keep(place, tag, `${path}.${chosen}`, file);
  return { file, format: chosen };
}

/**
 * Answers `?src=…&w=…` with an image of `source` in one of the widths, and keeps it in a folder.
 * @example
 * ```ts
 * const photos = storage.s3({ bucket: "photos" });
 * export const GET = imageRoute({ source: photos, widths: [320, 640, 1280] });
 * ```
 */
export function imageRoute(options: ImageRouteOptions): (ctx: Ctx) => Promise<Response> {
  const images = new Images(options);
  return async (ctx) => {
    if (ctx.method !== "GET" && ctx.method !== "HEAD") {
      const message = `The method ${ctx.method} is not one of GET, HEAD`;
      throw new HttpError(NOT_ALLOWED, message, { headers: [["allow", "GET, HEAD"]] });
    }
    try {
      return await images.answer(ctx);
    } catch (error) {
      const status = error instanceof StorageError ? STATUS.get(error.code) : undefined;
      if (status === undefined || !(error instanceof Error)) {
        throw error;
      }
      throw new HttpError(status, error.message, { cause: error });
    }
  };
}
