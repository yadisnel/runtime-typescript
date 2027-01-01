// `localRoute`: the signed addresses of a bucket in a folder.

import { i64 } from "../num/convert.ts";
import type { Ctx } from "../web/context.ts";
import { HttpError } from "../web/http_error.ts";
import type { Admission, Bucket } from "./bucket.ts";
import { StorageError } from "./errors.ts";
import { programSetting } from "./native.ts";

const NO_CONTENT = 204;
const BAD_REQUEST = 400;
const FORBIDDEN = 403;
const NOT_FOUND = 404;
const NOT_ALLOWED = 405;
const CONTENT_TOO_LARGE = 413;
const METHODS = "GET, HEAD, PUT, POST";
const TYPE = "content-type";
/** The types of the objects that a browser shows, unless `storage.inline_types` says others: images without code. */
const INLINE_TYPES = "image/avif,image/gif,image/jpeg,image/png,image/webp";

/** The answers to the errors that are of the client. */
const STATUS = new Map<string, i32>([
  ["ERR_STORAGE_SIGNATURE", FORBIDDEN],
  ["ERR_STORAGE_KEY", BAD_REQUEST],
  ["ERR_STORAGE_OPTIONS", BAD_REQUEST],
]);

function tooLarge(size: i64): HttpError {
  return new HttpError(CONTENT_TOO_LARGE, `The object has more than ${size} bytes`);
}

/** The bytes of an upload, which has to have `size` when that is not below zero. */
async function* exactly(body: ReadableStream<Uint8Array>, size: i64): AsyncGenerator<Uint8Array> {
  let length: i64 = 0;
  for await (const chunk of body) {
    length += i64(chunk.length);
    if (size >= 0 && length > size) {
      throw tooLarge(size);
    }
    yield chunk;
  }
  if (length < size) {
    throw new HttpError(BAD_REQUEST, `The object has ${length} bytes and not ${size}`);
  }
}

/** Whether a browser shows an object of a type in place of saving it. */
function isInline(contentType: string): boolean {
  const types = (programSetting("storage.inline_types") || INLINE_TYPES).split(",");
  const type = contentType.replace(/;.*$/s, "").trim().toLowerCase();
  // A browser takes the last type of `image/png;,text/html`.
  return type !== "" && !contentType.includes(",") && types.includes(type);
}

async function read(bucket: Bucket, ctx: Ctx, key: string): Promise<Response> {
  await bucket.admit$("GET", key, ctx.url.searchParams);
  const object = await bucket.get(key);
  if (object === null) {
    throw new HttpError(NOT_FOUND, "Not Found");
  }
  const contentType = object.contentType ?? "application/octet-stream";
  const headers = new Headers([
    [TYPE, contentType],
    ["etag", `"${object.etag}"`],
    // Whoever uploaded the object may have written a page that would run as one of the program.
    ["content-security-policy", "sandbox; default-src 'none'"],
    ["x-content-type-options", "nosniff"],
  ]);
  if (!isInline(contentType)) {
    headers.set("content-disposition", "attachment");
  }
  if (object.cacheControl !== null) {
    headers.set("cache-control", object.cacheControl);
  }
  if (ctx.method === "HEAD") {
    await object.body.cancel();
    headers.set("content-length", `${object.size}`);
    return new Response(null, { headers });
  }
  return new Response(object.body, { headers });
}

async function write(bucket: Bucket, ctx: Ctx, key: string): Promise<Response> {
  const { size, contentType: signed } = await bucket.admit$("PUT", key, ctx.url.searchParams);
  const contentType = ctx.req.headers.get(TYPE) ?? "";
  if (signed !== "" && contentType !== signed) {
    throw new HttpError(FORBIDDEN, `The type of the object is not ${signed}`);
  }
  const { body } = ctx.req;
  const stream = body ?? new Blob([]).stream();
  const { etag } = await bucket.put(key, ReadableStream.from(exactly(stream, size)), {
    contentType,
  });
  return new Response(null, { headers: [["etag", `"${etag}"`]] });
}

/** The text of a field of a form; empty when there is none. */
function textIn(form: FormData, name: string): string {
  const value = form.get(name);
  return typeof value === "string" ? value : "";
}

/** Checks the fields of a form as S3 does: those that were signed have to be as they were. */
function checked(form: FormData, { key, contentType, size }: Admission): File {
  const file = form.get("file");
  if (!(file instanceof File)) {
    throw new HttpError(BAD_REQUEST, "The form has no `file`");
  }
  if (textIn(form, "key") !== key) {
    throw new HttpError(FORBIDDEN, "The key of the object is another one");
  }
  if (!textIn(form, "Content-Type").startsWith(contentType)) {
    throw new HttpError(FORBIDDEN, `The type of the object does not start with ${contentType}`);
  }
  if (size >= 0 && i64(file.size) > size) {
    throw tooLarge(size);
  }
  return file;
}

async function writeForm(bucket: Bucket, ctx: Ctx): Promise<Response> {
  const form = await ctx.req.formData();
  const admission = await bucket.admitForm$(textIn(form, "policy"), textIn(form, "signature"));
  const file = checked(form, admission);
  const contentType = textIn(form, "Content-Type");
  const { etag } = await bucket.put(admission.key, file.stream(), {
    contentType,
    size: i64(file.size),
  });
  return new Response(null, { status: NO_CONTENT, headers: [["etag", `"${etag}"`]] });
}

async function answered(bucket: Bucket, ctx: Ctx, key: string): Promise<Response> {
  switch (ctx.method) {
    case "GET":
    case "HEAD":
      return await read(bucket, ctx, key);
    case "PUT":
      return await write(bucket, ctx, key);
    case "POST":
      return await writeForm(bucket, ctx);
    default: {
      const message = `The method ${ctx.method} is not one of ${METHODS}`;
      throw new HttpError(NOT_ALLOWED, message, { headers: [["allow", METHODS]] });
    }
  }
}

/**
 * Answers the signed addresses of a bucket of `storage.local`, in a route that ends in `[...key]`.
 * @example
 * ```ts
 * const files = storage.local("uploads", { url: "/files" });
 * export const GET = localRoute(files);
 * ```
 */
export function localRoute(bucket: Bucket): (ctx: Ctx) => Promise<Response> {
  return async (ctx) => {
    try {
      return await answered(bucket, ctx, (ctx.rest$ ?? []).join("/"));
    } catch (error) {
      const status = error instanceof StorageError ? STATUS.get(error.code) : undefined;
      if (status === undefined || !(error instanceof Error)) {
        throw error;
      }
      throw new HttpError(status, error.message, { cause: error });
    }
  };
}
