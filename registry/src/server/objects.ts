// The archives, the IR and the documentation. The name of each object has the hash of its bytes, so none is written twice
// with others.
import type { Bytes } from "rt:bytes";
import { type Bucket, storage, type StoredObject } from "rt:storage";

import { settings } from "../config.ts";
import { checksumOf, digestOf } from "../lib/seal.ts";

type Kind = "archives" | "ir" | "documents";

/** What the registry keeps an object by. */
export interface Stored {
  readonly key: string;
  readonly checksum: string;
  readonly size: i64;
}

let bucket: Bucket | undefined;

/** The bucket of the settings. What they do not say comes from the environment, as in every program that uses S3. */
function remote(name: string): Bucket {
  const { region, endpoint, accessKeyId, secretAccessKey } = settings().storage;
  const options: Parameters<typeof storage.s3>[0] = { bucket: name, region };
  if (endpoint !== undefined) {
    options.endpoint = endpoint;
  }
  if (accessKeyId !== undefined) {
    options.accessKeyId = accessKeyId;
  }
  if (secretAccessKey !== undefined) {
    options.secretAccessKey = secretAccessKey;
  }
  return storage.s3(options);
}

function opened(): Bucket {
  if (bucket === undefined) {
    const { bucket: name, folder } = settings().storage;
    bucket = name === "" ? storage.local(folder) : remote(name);
  }
  return bucket;
}

/** The name of the object of some bytes. */
export function keyOf(kind: Kind, checksum: string): string {
  return `${kind}/${digestOf(checksum)}`;
}

/** Keeps some bytes. */
export async function keep(kind: Kind, bytes: Bytes, contentType: string): Promise<Stored> {
  const checksum = checksumOf(bytes);
  const key = keyOf(kind, checksum);
  await opened().put(key, bytes, { contentType });
  return { key, checksum, size: bytes.length };
}

/** An object that the database names. One that is not there is a fault of the registry, not of who asks. */
export async function read(key: string): Promise<StoredObject> {
  const object = await opened().get(key);
  if (object === null) {
    throw new Error(`the storage does not have the object ${key}`);
  }
  return object;
}
