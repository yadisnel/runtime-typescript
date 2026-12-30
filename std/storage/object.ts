// What a bucket says of an object, and the bytes of one (051 FR-001).

import { bytesOver } from "../bytes/bytes.ts";
import { HashMap } from "../collections/structures/hashmap.ts";
import type { Call } from "../lang/calls.ts";
import { type Timestamp, timestampOf } from "../time/timestamp.ts";
import { answered, answeredNow, LEAVE, READ, storageCall } from "./calls.ts";

/** The place of the first name of the metadata in the texts of an answer. */
const METADATA = 4;

/** What a bucket knows of an object. */
export interface ObjectInfo {
  /** The key of the object, or how the keys of a group start. */
  key: string;
  size: i64;
  etag: string;
  lastModified: Timestamp | null;
  /** This one and the next two are not in a list. */
  contentType: string | null;
  cacheControl: string | null;
  metadata: HashMap<string, string>;
  /** Whether it is a group of a list with a delimiter. */
  isPrefix: boolean;
}

/** An object of a bucket with its bytes. */
export interface StoredObject extends ObjectInfo {
  /** The bytes, or those of the range. Whoever does not read them all cancels the stream. */
  body: ReadableStream<Uint8Array>;
}

/** The time of a second, which is below zero when the storage gave none. */
export function timeOf(second: i64): Timestamp | null {
  return second < 0 ? null : timestampOf(second, 0);
}

/** What `GET` and `HEAD` say of an object. */
export function infoOf(call: Call): ObjectInfo {
  const texts = call.texts();
  const metadata = new HashMap<string, string>();
  for (let place = METADATA; place + 1 < texts.length; place += 2) {
    metadata.set(texts[place] ?? "", texts[place + 1] ?? "");
  }
  const [key = "", etag = "", contentType = "", cacheControl = ""] = texts;
  return {
    key,
    size: call.numberAt(0),
    etag,
    lastModified: timeOf(call.numberAt(1)),
    contentType: contentType === "" ? null : contentType,
    cacheControl: cacheControl === "" ? null : cacheControl,
    metadata,
    isPrefix: false,
  };
}

/** The bytes of the object that the runtime reads with the number `id`. */
export function streamOf(id: i64): ReadableStream<Uint8Array> {
  return new ReadableStream<Uint8Array>({
    pull: async (controller) => {
      const call = await answered(storageCall(READ).number(id));
      const bytes = bytesOver({ bytes: call.bytesAt(0), start: 0, length: call.numberAt(0) });
      call.end();
      if (bytes.length === 0) {
        controller.close();
      } else {
        controller.enqueue(bytes.toUint8Array());
      }
    },
    cancel: () => {
      answeredNow(storageCall(LEAVE).number(id)).end();
    },
  });
}
