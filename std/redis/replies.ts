// The replies of the commands as the types of their methods (037 FR-001).
import { Bytes } from "../bytes/bytes.ts";
import { HashMap } from "../collections/structures/hashmap.ts";
import { Duration } from "../time/duration.ts";
import { fitting } from "../time/native.ts";
import type { RespValue } from "./calls.ts";
import { RedisError } from "./errors.ts";

/** An entry of a stream. */
export interface StreamEntry {
  id: string;
  fields: [string, string][];
}

/** The entries of each stream. */
export type StreamEntries = { stream: string; entries: StreamEntry[] }[];

function unexpected(): RedisError {
  return new RedisError("the server gave a reply of another command", "ERR_REDIS_PROTOCOL", "");
}

export function textOrNull(reply: RespValue): string | null {
  if (reply === null || typeof reply === "string") {
    return reply;
  }
  throw unexpected();
}

export function text(reply: RespValue): string {
  if (typeof reply === "string") {
    return reply;
  }
  throw unexpected();
}

export function bytesOrNull(reply: RespValue): Bytes | null {
  if (reply === null || reply instanceof Bytes) {
    return reply;
  }
  throw unexpected();
}

export function integer(reply: RespValue): i64 {
  if (typeof reply === "number") {
    const whole = fitting<i64 | f64, i64>(reply);
    if (whole !== null) {
      return whole;
    }
  }
  throw unexpected();
}

export function double(reply: RespValue): f64 {
  if (typeof reply === "number") {
    return Number(reply);
  }
  throw unexpected();
}

export function list(reply: RespValue): RespValue[] {
  if (reply === null) {
    return [];
  }
  if (Array.isArray(reply)) {
    return reply;
  }
  throw unexpected();
}

export function texts(reply: RespValue): string[] {
  return list(reply).map(text);
}

/** Two values that go together: an array of two. */
function pair(reply: RespValue): [RespValue, RespValue] {
  const [first, second] = list(reply);
  if (first === undefined || second === undefined) {
    throw unexpected();
  }
  return [first, second];
}

export function scored(reply: RespValue): [string, f64][] {
  return list(reply).map((item) => {
    const [member, score] = pair(item);
    return [text(member), double(score)];
  });
}

export function hash(reply: RespValue): HashMap<string, string> {
  const fields = new HashMap<string, string>();
  for (const item of list(reply)) {
    const [name, value] = pair(item);
    fields.set(text(name), text(value));
  }
  return fields;
}

export function firstOf(reply: RespValue): [string, string] | null {
  if (reply === null) {
    return null;
  }
  const [key, value] = pair(reply);
  return [text(key), text(value)];
}

/** The next cursor of a search and what it found. */
export function page(reply: RespValue): { cursor: string; keys: string[] } {
  const [cursor, keys] = pair(reply);
  return { cursor: text(cursor), keys: texts(keys) };
}

/** An entry that was deleted has no fields. */
function entry(reply: RespValue): StreamEntry {
  const [first, second] = list(reply);
  const values = second === undefined ? [] : texts(second);
  const fields: [string, string][] = [];
  for (let at = 0; at + 1 < values.length; at += 2) {
    fields.push([values[at] ?? "", values[at + 1] ?? ""]);
  }
  return { id: text(first ?? null), fields };
}

export function streams(reply: RespValue): StreamEntries {
  return list(reply).map((item) => {
    const [stream, entries] = pair(item);
    return { stream: text(stream), entries: list(entries).map(entry) };
  });
}

export function same(reply: RespValue): RespValue {
  return reply;
}

export function nothing(_reply: RespValue): void {}

export function flag(reply: RespValue): boolean {
  return integer(reply) !== 0;
}

export function doubleOrNull(reply: RespValue): f64 | null {
  return reply === null ? null : double(reply);
}

export function textsOrNull(reply: RespValue): (string | null)[] {
  return list(reply).map(textOrNull);
}

/** The time that a key has left: -1 for one without a limit and -2 for one that does not exist. */
export function timeLeft(reply: RespValue): Duration | null {
  const millis = integer(reply);
  return millis < 0 ? null : Duration.millis(millis);
}
