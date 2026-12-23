// What shares its bytes (024 FR-002). The test has 256 MiB of memory, which an arena keeps until the program ends, and a
// copy in each round would need 8 GiB.
import { Bytes, BytesMut, Reader } from "rt:bytes";
import type { i64 } from "rt:num";

const SIZE = 8_388_608;
const ROUNDS = 1000;

function slices(whole: Bytes): i64 {
  let total: i64 = 0;
  for (let round = 0; round < ROUNDS; round += 1) {
    total += whole.slice(1).length;
    total += Bytes.view(whole.asUint8Array() as Uint8Array).length;
  }
  return total;
}

function parts(whole: Bytes): i64 {
  let total: i64 = 0;
  for (let round = 0; round < ROUNDS; round += 1) {
    for (const part of whole.split(Bytes.from("no such bytes"))) {
      total += part.length;
    }
    total += new Reader(whole).bytes(8_388_600).length;
  }
  return total;
}

/** The parts that a buffer of 8 MiB is cut in, one a round, and what is left of it. */
function cuts(): string {
  const buffer = new BytesMut(8_388_608);
  buffer.append(new Uint8Array(SIZE));
  let total: i64 = 0;
  for (let round = 0; round < ROUNDS; round += 1) {
    total += buffer.splitTo(8).length;
  }
  return `${total} ${buffer.freeze().length} ${buffer.capacity}`;
}

/** Reads 100 000 fields of a frame of 1 MB (story 1). */
function fields(): string {
  const reader = new Reader(Bytes.view(new Uint8Array(1_000_000).fill(1)));
  let count = 0;
  let sum: i64 = 0;
  while (reader.remaining >= 10) {
    sum += reader.u16be();
    sum += reader.bytes(8).length;
    count += 1;
  }
  return `${count} ${sum}`;
}

export function run(): string {
  const whole = Bytes.view(new Uint8Array(SIZE));
  return [`${slices(whole)}`, `${parts(whole)}`, cuts(), fields()].join("\n");
}
