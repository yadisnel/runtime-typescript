// The buckets of `rt:storage`.

import { HashMap } from "../collections/structures/hashmap.ts";
import type { Call } from "../lang/calls.ts";
import { floorDiv } from "../time/calendar.ts";
import type { Duration } from "../time/duration.ts";
import {
  ADMIT,
  ADMIT_FORM,
  answered,
  answeredNow,
  COPY,
  DELETE,
  GET,
  HEAD,
  LIST,
  NONE,
  PRESIGN_GET,
  PRESIGN_POST,
  PRESIGN_PUT,
  PUT,
  storageCall,
} from "./calls.ts";
import { StorageError } from "./errors.ts";
import { infoOf, type ObjectInfo, type StoredObject, streamOf, timeOf } from "./object.ts";
import { observed } from "./observed.ts";
import { type ObjectBody, sent, sizeOf } from "./upload.ts";

const NANOS_PER_SECOND: i64 = 1000000000;

/** What a bucket keeps with an object. */
export interface PutOptions {
  contentType?: string;
  cacheControl?: string;
  metadata?: HashMap<string, string>;
  /** How many bytes a stream has, when it is known. */
  size?: i64;
}

/** Which objects of a bucket a list has. `delimiter` groups the keys that are equal up to it. */
export interface ListOptions {
  prefix?: string;
  delimiter?: string;
}

/** The address and the fields of a form that uploads a file to a bucket. */
export interface PresignedForm {
  url: string;
  fields: HashMap<string, string>;
}

/** What a signed address lets go in. */
export interface Admission {
  key: string;
  /** Empty for any. */
  contentType: string;
  /** Below zero for any. */
  size: i64;
}

/** The number of an option that counts bytes, which has the name `name`. */
function given(value: i64 | undefined, name: string): i64 {
  if (value !== undefined && value < 0) {
    throw new StorageError(`${name} is ${value}, and it is 0 at least`, "ERR_STORAGE_OPTIONS");
  }
  return value ?? NONE;
}

/** The seconds of a time. One below zero is as none, which is no time for an address. */
function secondsOf(expires: Duration): i64 {
  const seconds = floorDiv(expires.totalNanos, NANOS_PER_SECOND);
  return seconds < 0 ? 0 : seconds;
}

async function textOf(call: Call): Promise<string> {
  await answered(call);
  const text = call.textAt(0);
  call.end();
  return text;
}

async function done(call: Call): Promise<void> {
  (await answered(call)).end();
}

/** The objects of a page and then its groups. */
function pageOf(call: Call): ObjectInfo[] {
  const count = call.numberAt(0);
  const page: ObjectInfo[] = [];
  const texts = call.texts();
  const add = (key: string, etag: string, size: i64, second: i64, isPrefix: boolean): void => {
    page.push({
      key,
      size,
      etag,
      lastModified: timeOf(second),
      contentType: null,
      cacheControl: null,
      metadata: new HashMap(),
      isPrefix,
    });
  };
  let text = 1;
  for (let at: i64 = 0; at < count; at += 1) {
    const [key = "", etag = ""] = texts.slice(text, text + 2);
    add(key, etag, call.numberAt(2 * at + 1), call.numberAt(2 * at + 2), false);
    text += 2;
  }
  for (const prefix of texts.slice(text)) {
    add(prefix, "", 0, NONE, true);
  }
  return page;
}

/**
 * The objects of a server or of a folder. Each core has its own connections.
 * @example
 * ```ts
 * import { Duration } from "rt:time";
 * async function save(bucket: Bucket, photo: Uint8Array): Promise<string> {
 *   await bucket.put("photos/1.png", photo, { contentType: "image/png" });
 *   return await bucket.presignGet("photos/1.png", Duration.minutes(10));
 * }
 * ```
 */
export class Bucket {
  readonly #id: i64;
  /** The name of the bucket in its server; empty for a folder. */
  readonly #name: string;

  constructor(id: i64, name: string) {
    this.#id = id;
    this.#name = name;
  }

  #call(operation: i64): Call {
    return storageCall(operation).number(this.#id);
  }

  async put(key: string, body: ObjectBody, options: PutOptions = {}): Promise<{ etag: string }> {
    const size = sizeOf(body) ?? options.size;
    const count = given(size, "size");
    const call = this.#call(PUT)
      .number(count)
      .text(key)
      .text(options.contentType ?? "")
      .text(options.cacheControl ?? "");
    for (const [name, value] of options.metadata ?? new HashMap<string, string>()) {
      call.text(name).text(value);
    }
    answeredNow(call);
    const id = call.numberAt(0);
    call.end();
    return { etag: await observed(this.#name, "put", () => sent(id, body, size)) };
  }

  /** The object with its bytes, or those from the first to the last of `range`; `null` when there is none. */
  async get(key: string, options: { range?: [i64, i64] } = {}): Promise<StoredObject | null> {
    const first = given(options.range?.[0], "the start of range");
    const last = given(options.range?.[1], "the end of range");
    const call = this.#call(GET).number(first).number(last).text(key);
    await observed(this.#name, "get", () => answered(call));
    const isThere = call.textAt(0) !== "";
    const object = isThere ? { ...infoOf(call), body: streamOf(call.numberAt(2)) } : null;
    call.end();
    return object;
  }

  async head(key: string): Promise<ObjectInfo | null> {
    const call = this.#call(HEAD).text(key);
    await observed(this.#name, "head", () => answered(call));
    const info = call.textAt(0) === "" ? null : infoOf(call);
    call.end();
    return info;
  }

  /** Deletes an object. One that is not there is no error. */
  async delete(key: string): Promise<void> {
    await observed(this.#name, "delete", () => done(this.#call(DELETE).text(key)));
  }

  async deleteMany(keys: string[]): Promise<void> {
    if (keys.length === 0) {
      return;
    }
    const call = this.#call(DELETE);
    for (const key of keys) {
      call.text(key);
    }
    await observed(this.#name, "delete_many", () => done(call));
  }

  /** The objects in the order of their keys. The groups of a `delimiter` go after the objects of their page. */
  async *list({ prefix = "", delimiter = "" }: ListOptions = {}): AsyncIterable<ObjectInfo> {
    let next = "";
    do {
      const call = this.#call(LIST).text(prefix).text(delimiter).text(next);
      await observed(this.#name, "list", () => answered(call));
      next = call.textAt(0);
      const page = pageOf(call);
      call.end();
      yield* page;
    } while (next !== "");
  }

  async copy(from: string, to: string): Promise<void> {
    await observed(this.#name, "copy", () => done(this.#call(COPY).text(from).text(to)));
  }

  async presignGet(key: string, expires: Duration): Promise<string> {
    return await textOf(this.#call(PRESIGN_GET).number(secondsOf(expires)).number(NONE).text(key));
  }

  async presignPut(
    key: string,
    expires: Duration,
    options: { contentType?: string; size?: i64 } = {},
  ): Promise<string> {
    const size = given(options.size, "size");
    const call = this.#call(PRESIGN_PUT).number(secondsOf(expires)).number(size);
    return await textOf(call.text(key).text(options.contentType ?? ""));
  }

  async presignPost(
    key: string,
    expires: Duration,
    conditions: { maxSize?: i64; contentTypePrefix?: string } = {},
  ): Promise<PresignedForm> {
    const maxSize = given(conditions.maxSize, "maxSize");
    const call = this.#call(PRESIGN_POST)
      .number(secondsOf(expires))
      .number(maxSize)
      .text(key)
      .text(conditions.contentTypePrefix ?? "");
    const [url = "", ...rest] = (await answered(call)).texts();
    call.end();
    const fields = new HashMap<string, string>();
    for (let place = 0; place + 1 < rest.length; place += 2) {
      fields.set(rest[place] ?? "", rest[place + 1] ?? "");
    }
    return { url, fields };
  }

  /** What a request to a signed address of a folder may do. */
  async admit$(method: string, key: string, query: URLSearchParams): Promise<Admission> {
    const call = this.#call(ADMIT).text(method).text(key);
    for (const [name, value] of query) {
      call.text(name).text(value);
    }
    return await admissionOf(call);
  }

  /** What a signed form of a folder may do. */
  async admitForm$(policy: string, signature: string): Promise<Admission> {
    return await admissionOf(this.#call(ADMIT_FORM).text(policy).text(signature));
  }
}

async function admissionOf(call: Call): Promise<Admission> {
  await answered(call);
  const admission = { key: call.textAt(0), contentType: call.textAt(1), size: call.numberAt(0) };
  call.end();
  return admission;
}
