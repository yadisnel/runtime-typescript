// Where `imageRoute` takes its images from (051 FR-005).

import { Bytes } from "../bytes/bytes.ts";
import { type HttpClient, httpClient, wholeFrom } from "../http/client/client.ts";
import { strictPolicy } from "../http/client/options.ts";
import { HttpError } from "../web/http_error.ts";
import type { Bucket } from "./bucket.ts";

const NOT_FOUND = 404;
const GONE = 410;
const BAD_REQUEST = 400;
const CONTENT_TOO_LARGE = 413;
const BAD_GATEWAY = 502;
/** How long a server of images may take. */
const PATIENCE = 30000;
const REMOTE = /^[a-z][a-z0-9+.-]*:/i;

/** What gives the images of one place. */
export interface ImageSource {
  /** What changes when the image does; `null` when there is no image. */
  tag(): Promise<string | null>;
  /** The file, or `null` when there is none. */
  read(): Promise<Bytes | null>;
}

function tooLarge(most: i64): HttpError {
  return new HttpError(CONTENT_TOO_LARGE, `The image has more than ${most} bytes`);
}

class StoredImage implements ImageSource {
  readonly #bucket: Bucket;
  readonly #key: string;
  readonly #most: i64;

  constructor(bucket: Bucket, key: string, most: i64) {
    this.#bucket = bucket;
    this.#key = key;
    this.#most = most;
  }

  async tag(): Promise<string | null> {
    return (await this.#bucket.head(this.#key))?.etag ?? null;
  }

  async read(): Promise<Bytes | null> {
    const object = await this.#bucket.get(this.#key);
    if (object === null) {
      return null;
    }
    if (object.size > this.#most) {
      await object.body.cancel();
      throw tooLarge(this.#most);
    }
    return Bytes.view(await new Response(object.body).bytes());
  }
}

let remote: HttpClient | undefined;

/** The client for addresses that come from outside. */
function outside(): HttpClient {
  remote ??= httpClient({ policy: strictPolicy() });
  return remote;
}

/** Whether there is an image, by the status of the answer of its server. */
function isThere(url: URL, status: number): boolean {
  if (status === NOT_FOUND || status === GONE) {
    return false;
  }
  if (status < 200 || status >= 300) {
    throw new HttpError(BAD_GATEWAY, `${url.host} answered ${status}`, { expose: true });
  }
  return true;
}

class RemoteImage implements ImageSource {
  readonly #url: URL;
  readonly #most: i64;

  constructor(url: URL, most: i64) {
    this.#url = url;
    this.#most = most;
  }

  async tag(): Promise<string | null> {
    const { status, headers } = await outside().head(this.#url);
    const tag = headers.get("etag") ?? headers.get("last-modified");
    return isThere(this.#url, status) ? tag ?? headers.get("content-length") ?? "" : null;
  }

  async read(): Promise<Bytes | null> {
    const signal = AbortSignal.timeout(PATIENCE);
    const { status, body } = await wholeFrom(outside(), this.#url, this.#most, signal);
    if (!isThere(this.#url, Number(status))) {
      return null;
    }
    if (body === null) {
      throw tooLarge(this.#most);
    }
    return body;
  }
}

/** Whether `allowed` has the host of `url`, or an address that ends in a slash and is how `url` starts. */
function isAllowed(url: URL, allowed: readonly string[]): boolean {
  return allowed.some((one) =>
    one.includes("://") ? one.endsWith("/") && url.href.startsWith(one) : url.host === one);
}

/** The image that a request names: the key of an object, or the address of one of the servers in `allowed`. */
export function sourceOf(
  src: string,
  bucket: Bucket,
  allowed: readonly string[],
  most: i64,
): ImageSource {
  if (!REMOTE.test(src)) {
    return new StoredImage(bucket, src, most);
  }
  const url = URL.parse(src);
  if (url === null || url.protocol !== "https:" || !isAllowed(url, allowed)) {
    throw new HttpError(BAD_REQUEST, "The address of `src` is not one of those allowed");
  }
  return new RemoteImage(url, most);
}
