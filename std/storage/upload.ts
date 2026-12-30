// The bytes that go to an object, one piece after another (051 FR-002).

import { Bytes, bytesOver, partOfAny } from "../bytes/bytes.ts";
import { answered, answeredNow, CANCEL, FINISH, storageCall, WRITE } from "./calls.ts";
import { StorageError } from "./errors.ts";

/** What a bucket can keep. */
export type ObjectBody = Bytes | Uint8Array | string | ReadableStream<Uint8Array>;

/** How many bytes go at once to the runtime, which copies them. */
const PIECE: i64 = 1048576;

/** How many bytes `body` has; nothing for a stream. */
export function sizeOf(body: ObjectBody): i64 | undefined {
  if (body instanceof ReadableStream) {
    return undefined;
  }
  return bytesOf(body).length;
}

/** The bytes of the program, which may not write them while they go. */
function bytesOf(body: Bytes | Uint8Array | string): Bytes {
  if (body instanceof Bytes) {
    return body;
  }
  return typeof body === "string" ? Bytes.from(body) : bytesOver(partOfAny(body));
}

function otherSize(size: i64): StorageError {
  return new StorageError(`the stream does not have ${size} bytes`, "ERR_STORAGE_OPTIONS");
}

async function write(id: i64, bytes: Bytes): Promise<void> {
  let at: i64 = 0;
  while (at < bytes.length) {
    const piece = partOfAny(bytes.slice(at, at + PIECE));
    (await answered(storageCall(WRITE).number(id).bytes(piece))).end();
    at += PIECE;
  }
}

async function writeAll(
  id: i64,
  stream: ReadableStream<Uint8Array>,
  size: i64 | undefined,
): Promise<void> {
  const reader = stream.getReader();
  let length: i64 = 0;
  try {
    while (true) {
      const { done, value } = await reader.read();
      if (done && size !== undefined && length !== size) {
        throw otherSize(size);
      }
      if (done) {
        return;
      }
      const bytes = bytesOf(value);
      length += bytes.length;
      if (size !== undefined && length > size) {
        throw otherSize(size);
      }
      await write(id, bytes);
    }
  } catch (error) {
    await reader.cancel(error instanceof Error ? error : undefined);
    throw error;
  }
}

/** Sends `body`, which has `size` bytes when that is known, to the upload `id` and gives the tag of its object. What fails leaves no upload. */
export async function sent(id: i64, body: ObjectBody, size: i64 | undefined): Promise<string> {
  try {
    await (body instanceof ReadableStream ? writeAll(id, body, size) : write(id, bytesOf(body)));
  } catch (error) {
    answeredNow(storageCall(CANCEL).number(id)).end();
    throw error;
  }
  const call = await answered(storageCall(FINISH).number(id));
  const etag = call.textAt(0);
  call.end();
  return etag;
}
