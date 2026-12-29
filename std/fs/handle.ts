// Open files (031 FR-001).

import { type Bytes, partOfAny } from "../bytes/bytes.ts";
import { bytesCopy } from "../bytes/native.ts";
import type { Call } from "../lang/calls.ts";
import {
  answered,
  done,
  endNow,
  fsCall,
  HANDLE_CLOSE,
  HANDLE_READ,
  HANDLE_READ_ALL,
  HANDLE_STAT,
  HANDLE_SYNC,
  HANDLE_TRUNCATE,
  HANDLE_WRITE,
  NONE,
  numberFrom,
  OPEN,
  pathCall,
} from "./calls.ts";
import { bytesFrom, dataOf, modeOf, pathOf } from "./file.ts";
import { type FileInfo, infoFrom } from "./info.ts";

type OpenFlags = "r" | "r+" | "w" | "w+" | "a" | "a+" | "wx";

/** The bits of `OpenHow` in `crates/rt-std-fs/src/handle.rs`. */
const READS: i64 = 1;
const WRITES: i64 = 2;
const APPENDS: i64 = 4;
const CREATES: i64 = 8;
const EMPTIES: i64 = 16;
const IS_NEW: i64 = 32;

function bitsOf(flags: OpenFlags): i64 {
  switch (flags) {
    case "r":
      return READS;
    case "r+":
      return READS + WRITES;
    case "w":
      return WRITES + CREATES + EMPTIES;
    case "w+":
      return READS + WRITES + CREATES + EMPTIES;
    case "a":
      return APPENDS + CREATES;
    case "a+":
      return READS + APPENDS + CREATES;
    case "wx":
      return WRITES + IS_NEW;
  }
}

let opened: (id: i64) => FileHandle;

/** A file that `open` gives. A position does not move the place where the next read or write without one starts. */
export class FileHandle {
  readonly #id: i64;

  static {
    opened = (id) => new FileHandle(id);
  }

  private constructor(id: i64) {
    this.#id = id;
  }

  #call(operation: i64): Call {
    return fsCall(operation).number(this.#id);
  }

  async read(buf: Uint8Array, position: i64 = NONE): Promise<i64> {
    const part = partOfAny(buf);
    const call = await answered(this.#call(HANDLE_READ).number(part.length).number(position));
    const count = call.numberAt(0);
    bytesCopy(part.bytes, part.start, call.bytesAt(0), 0, count);
    call.end();
    return count;
  }

  async write(data: Bytes | Uint8Array | string, position: i64 = NONE): Promise<i64> {
    const call = this.#call(HANDLE_WRITE).number(position).bytes(partOfAny(dataOf(data)));
    return await numberFrom(call);
  }

  async readAll(): Promise<Bytes> {
    return await bytesFrom(this.#call(HANDLE_READ_ALL));
  }

  async stat(): Promise<FileInfo> {
    return await infoFrom(this.#call(HANDLE_STAT));
  }

  async truncate(length: i64): Promise<void> {
    await done(this.#call(HANDLE_TRUNCATE).number(length));
  }

  async sync(): Promise<void> {
    await done(this.#call(HANDLE_SYNC));
  }

  async close(): Promise<void> {
    endNow(this.#call(HANDLE_CLOSE));
  }

  async [Symbol.asyncDispose](): Promise<void> {
    await this.close();
  }
}

export async function open(path: string | URL, flags: OpenFlags = "r", mode?: i32): Promise<
  FileHandle,
> {
  const call = pathCall(OPEN, pathOf(path)).number(bitsOf(flags)).number(modeOf(mode));
  return opened(await numberFrom(call));
}
