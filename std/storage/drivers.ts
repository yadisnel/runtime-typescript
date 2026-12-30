// Where the buckets of `rt:storage` are (051 FR-002, FR-006).

import { Bucket } from "./bucket.ts";
import { answeredNow, NONE, OPEN_LOCAL, OPEN_REMOTE, storageCall } from "./calls.ts";

/** The path of the server that takes the signed addresses of a folder. */
const LOCAL_URL = "/_rt/storage";

/** The bucket of an S3 server and its keys. */
export interface S3Options {
  bucket: string;
  region?: string;
  endpoint?: string;
  accessKeyId?: string;
  secretAccessKey?: string;
  sessionToken?: string;
  forcePathStyle?: boolean;
}

function styleOf(forcePathStyle: boolean | undefined): i64 {
  if (forcePathStyle === undefined) {
    return NONE;
  }
  return forcePathStyle ? 1 : 0;
}

/**
 * A bucket of S3, or of a server that speaks as it does.
 * @example
 * ```ts
 * const photos = storage.s3({ bucket: "photos", region: "eu-west-1" });
 * async function remove(key: string): Promise<void> {
 *   await photos.delete(key);
 * }
 * ```
 */
export function s3(options: S3Options): Bucket {
  const call = answeredNow(
    storageCall(OPEN_REMOTE)
      .number(styleOf(options.forcePathStyle))
      .text(options.bucket)
      .text(options.region ?? "")
      .text(options.endpoint ?? "")
      .text(options.accessKeyId ?? "")
      .text(options.secretAccessKey ?? "")
      .text(options.sessionToken ?? ""),
  );
  const bucket = new Bucket(call.numberAt(0), options.bucket);
  call.end();
  return bucket;
}

/**
 * A bucket in the folder `dir`. `url` is where the program has its `localRoute`.
 * @example
 * ```ts
 * import { tempDir } from "rt:fs";
 * await using folder = await tempDir();
 * const files = storage.local(folder.path);
 * await files.put("notes.txt", "hello");
 * console.log((await files.head("notes.txt"))?.size); // 5
 * ```
 */
export function local(dir: string, { url = LOCAL_URL }: { url?: string } = {}): Bucket {
  const call = answeredNow(storageCall(OPEN_LOCAL).text(dir).text(url));
  const bucket = new Bucket(call.numberAt(0), "");
  call.end();
  return bucket;
}
