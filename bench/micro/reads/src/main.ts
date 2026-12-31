// Reads much: integers of a buffer, a file that the system has in memory and a CSV of 1 GB that comes as a stream. It prints
// what each one takes, and by how much the CSV made the process grow.
import { Bytes, Reader } from "rt:bytes";
import { env } from "rt:config";
import { csv } from "rt:encoding";
import { readFile, readText } from "rt:fs";
import { i32 } from "rt:num";

const ROUNDS = 7;
const NANOSECONDS = 1_000_000;
const NUMBERS = 10_000_000;
const NUMBER_SIZE = 4;
const KIBIBYTE = 1024;
const CSV_SIZE = 1_000_000_000;
const ROWS_OF_CHUNK = 1_000;

/** With `PARTS=1000`, a run that measures nothing says whether everything goes well. */
const parts = i32.parse(env.get("PARTS") ?? "1");

interface Sale {
  id: i32;
  name: string;
  weight: number;
}

async function rounds(work: () => number | Promise<number>, size: number): Promise<number[]> {
  const times: number[] = [];
  const expected = await work();
  while (times.length < ROUNDS) {
    const begin = performance.now();
    const found = await work();
    times.push((performance.now() - begin) * NANOSECONDS / size);
    if (found !== expected) {
      throw new Error("A round gave another value");
    }
  }
  return times;
}

function sumOf(bytes: Bytes): number {
  const reader = new Reader(bytes);
  let sum = 0;
  while (reader.remaining > 0) {
    sum += reader.u32le();
  }
  return sum;
}

/** The most memory that the process has had, in KiB. */
async function peak(): Promise<number> {
  const status = await readText("/proc/self/status");
  return Number(/VmHWM:\s+(\d+)/.exec(status)?.[1] ?? "0");
}

function sales(chunks: number): ReadableStream<Uint8Array> {
  const row = "1234,A pair of shoes with a long name,59.95\r\n";
  const chunk = new TextEncoder().encode(row.repeat(ROWS_OF_CHUNK));
  const header = new TextEncoder().encode("id,name,weight\r\n");
  let left = chunks;
  return new ReadableStream({
    start(controller): void {
      controller.enqueue(header);
    },
    pull(controller): void {
      if (left === 0) {
        controller.close();
        return;
      }
      left -= 1;
      controller.enqueue(chunk.slice());
    },
  });
}

async function imported(): Promise<{ bytes: number; milliseconds: number }> {
  const bytes = "1234,A pair of shoes with a long name,59.95\r\n".length * ROWS_OF_CHUNK;
  const chunks = Math.ceil(CSV_SIZE / parts / bytes);
  const begin = performance.now();
  let rows = 0;
  for await (const sale of csv.reader<Sale>(sales(chunks))) {
    rows += sale.id === 1234 && sale.weight === 59.95 ? 1 : 0;
  }
  if (rows !== chunks * ROWS_OF_CHUNK) {
    throw new Error(`${rows} rows came`);
  }
  return { bytes: chunks * bytes, milliseconds: performance.now() - begin };
}

// The CSV goes first: the rest takes more memory than it may.
const before = await peak();
const stream = await imported();
const grown = (await peak() - before) * KIBIBYTE;

const count = Math.ceil(NUMBERS / parts);
const numbers = Bytes.from(
  Uint8Array.from({ length: count * NUMBER_SIZE }, (_, place) => place * 31 % 251),
);
const u32le = await rounds(() => sumOf(numbers), count);

const path = env.require("FILE");
const size = Number((await readFile(path)).length);
const file = await rounds(async () => Number((await readFile(path)).length), size);
console.log(JSON.stringify({ u32le, file, grown, stream }));
