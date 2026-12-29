import { Copied, Rehashed } from "../lang/collections.ts";
import { coreStopped } from "./errors.ts";
import {
  coreAsked,
  coreNext,
  coreId,
  coreSend,
  coreTake,
  coreWait,
  detached,
  elementAt,
  retyped,
} from "./native.ts";

/** What `coreNext` gives for a list and for nothing. */
const LIST: i32 = -2;
const NOTHING: i32 = -1;

/** A list with one value, whose type only the caller knows. */
interface Carried {
  readonly length: number;
}

/** A call to another core that has no answer yet. */
interface Asked {
  readonly core: i32;
  resolve(answer: Carried): void;
  reject(error: Error): void;
}

const asked: Map<i64, Asked> = new Map();
let last: i64 = 0;

/** Runs `f` on `core`, another one, and gives its result. */
export async function ask<T>(core: i32, f: () => T | Promise<T>): Promise<T> {
  const { promise, resolve, reject } = Promise.withResolvers<T>();
  last += 1;
  const id = last;
  const from = coreId();
  coreSend([() => detached(answer(from, id, f))], core);
  asked.set(id, {
    core,
    resolve(given) {
      resolve(elementAt(retyped<Carried, T[]>(given), 0));
    },
    reject,
  });
  coreAsked(1);
  return promise;
}

/** Runs `f` here for the call `id` of the core `from`, and sends it the result. */
async function answer<T>(from: i32, id: i64, f: () => T | Promise<T>): Promise<void> {
  try {
    const result = [await f()];
    coreSend([() => settle(id, result)], from);
  } catch (error) {
    fail(from, id, error instanceof Error ? error : new Error(String(error)));
  }
}

/** Sends `error` for the call `id` of the core `from`: its text alone when it holds something without a copy. */
function fail(from: i32, id: i64, error: Error): void {
  try {
    coreSend([() => settleError(id, error)], from);
  } catch {
    const plain = new Error(error.message);
    plain.name = error.name;
    if (error.code !== undefined) {
      plain.code = error.code;
    }
    coreSend([() => settleError(id, plain)], from);
  }
}

function settle<T>(id: i64, result: T[]): void {
  finish(id)?.resolve(retyped<T[], Carried>(result));
}

function settleError(id: i64, error: Error): void {
  finish(id)?.reject(error);
}

function finish(id: i64): Asked | undefined {
  const call = asked.get(id);
  if (asked.delete(id)) {
    coreAsked(-1);
  }
  return call;
}

/** Runs what comes from the other cores, one after another, for as long as this one lives. */
async function serve(): Promise<void> {
  for (;;) {
    const next = coreNext();
    if (next === NOTHING) {
      await coreWait();
    } else if (next === LIST) {
      const made: Copied[] = [];
      const list = coreTake<(() => void)[], Copied>(made);
      for (const part of made) {
        if (part instanceof Rehashed) {
          part.rehash();
        }
      }
      elementAt(list, 0)();
    } else {
      stopped(next);
    }
  }
}

/** Rejects what waits for `core`. */
function stopped(core: i32): void {
  for (const [id, call] of [...asked]) {
    if (call.core === core) {
      finish(id)?.reject(coreStopped(core));
    }
  }
}

detached(serve());
