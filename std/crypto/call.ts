// The calls of the runtime: the parts of the data as it takes them, and its answers.

import { Bytes, bytesOver, partOfAny } from "../bytes/bytes.ts";
import { bytesNew, bytesRead, type Handle, wholeOf } from "../bytes/native.ts";
import { errorOf } from "./errors.ts";
import { bytesLength, cryptoRun, cryptoStart } from "./native.ts";

export type Data = Bytes | Uint8Array | string;

/** The bytes of `data` where they are; those of a text are a copy in UTF-8. */
export function partOf(data: Data): ReturnType<typeof partOfAny> {
  return partOfAny(typeof data === "string" ? Bytes.from(data) : data);
}

/** The arrays of some data, and the places in them with the numbers after. */
interface Given {
  readonly parts: Handle[];
  readonly places: i64[];
}

function given(data: readonly Data[], numbers: readonly i64[]): Given {
  const parts: Handle[] = [];
  const places: i64[] = [];
  for (const item of data) {
    const part = partOf(item);
    parts.push(part.bytes);
    places.push(part.start, part.start + part.length);
  }
  for (const number of numbers) {
    places.push(number);
  }
  return { parts, places };
}

/** The bytes of an answer, or its error. */
export function answerOf(out: Handle): Bytes {
  const failure = bytesRead<1, u8>(out, 0, false);
  const answer = bytesOver({ bytes: out, start: 1, length: wholeOf(bytesLength(out)) - 1 });
  if (failure !== 0) {
    throw errorOf(failure, answer.toText());
  }
  return answer;
}

/** The answer of an operation of `native.ts`. */
export function run(operation: i32, data: readonly Data[], numbers: readonly i64[] = []): Bytes {
  const { parts, places } = given(data, numbers);
  const out = bytesNew(0);
  cryptoRun(operation, parts, places, out);
  return answerOf(out);
}

/** The answer of an operation that says yes or no. */
export function check(
  operation: i32,
  data: readonly Data[],
  numbers: readonly i64[] = [],
): boolean {
  return run(operation, data, numbers).at(0) === 1;
}

/** The answer of a slow operation, which runs on another thread. */
export async function runApart(
  operation: i32,
  data: readonly Data[],
  numbers: readonly i64[],
): Promise<Bytes> {
  const { parts, places } = given(data, numbers);
  const out = bytesNew(0);
  await cryptoStart(operation, parts, places, out);
  return answerOf(out);
}

/** The number of `name`, its place in `names`. */
export function numberIn<Name extends string>(names: readonly Name[], name: Name): i64 {
  return wholeOf(names.indexOf(name));
}
