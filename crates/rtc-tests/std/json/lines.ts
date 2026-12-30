// The values of a text with one in each line, read and written as they are asked for (026 FR-007).
import { json } from "rt:json";
import { ValidationError } from "rt:validate";

interface Row {
  id: i32;
  name: string;
}

const lines: string[] = [];

function print(...values: unknown[]): void {
  lines.push(values.map((value) => String(value)).join(" "));
}

/** The chunks of a source, which tells when each one is taken and when it is left. */
async function* told(chunks: string[]): AsyncGenerator<string, void, void> {
  try {
    for (const chunk of chunks) {
      print("take", JSON.stringify(chunk));
      yield chunk;
    }
  } finally {
    print("leave");
  }
}

function* counted(): Generator<Row, void, void> {
  try {
    for (let id: i32 = 1; id < 100; id += 1) {
      print("make", id);
      yield { id, name: `n${id}` };
    }
  } finally {
    print("stop");
  }
}

function bytesOf(text: string, size: number): ReadableStream<Uint8Array> {
  const bytes = new TextEncoder().encode(text);
  const chunks: Uint8Array[] = [];
  for (let start = 0; start < bytes.length; start += size) {
    chunks.push(bytes.slice(start, start + size));
  }
  return ReadableStream.from(chunks);
}

async function read(source: ReadableStream<Uint8Array> | AsyncIterable<string>): Promise<void> {
  try {
    for await (const row of json.parseLines<Row>(source)) {
      print(row.id, row.name);
    }
    print("end");
  } catch (error) {
    if (error instanceof ValidationError) {
      print(error.issues.map(({ path, code }) => `${path} ${code}`).join());
    } else if (error instanceof SyntaxError) {
      print(error.code, error.message);
    } else {
      print("another error");
    }
  }
}

export async function run(): Promise<string> {
  // The second value is in the chunk of the first, which is taken once.
  await read(told(['{"id":1,"name":"a"}\n{"id":2,"na', 'me":"b"}\r\n\n \t\n', '{"id":3,"name":"c"}']));
  // Each byte alone, with a character of four.
  await read(bytesOf('{"id":4,"name":"ñ😀"}\n{"id":5,"name":"e"}\n', 1));
  await read(told([]));

  await read(told(['{"id":6,"name":"f"}\n\n{"id":7,\n', "more"]));
  await read(told(['{"id":"8","name":"h"}\n', "more"]));
  await read(ReadableStream.from([new Uint8Array([0x22, 0xff, 0x22, 0x0a])]));
  await read(ReadableStream.from([new Uint8Array([0x0a, 0xc3])]));

  for await (const row of json.parseLines<Row>(told(['{"id":9,"name":"i"}\n', "more"]))) {
    print("only", row.id);
    break;
  }

  const reader = json.stringifyLines(counted()).getReader();
  print("nothing yet");
  for (let turn = 0; turn < 2; turn += 1) {
    const { value } = await reader.read();
    print(value instanceof Uint8Array ? JSON.stringify(new TextDecoder().decode(value)) : "no bytes");
  }
  await reader.cancel();

  const rows: Row[] = [{ id: 10, name: "a\nb" }, { id: 11, name: "k" }];
  await read(json.stringifyLines(rows));
  await read(json.stringifyLines(json.parseLines<Row>(told(['{"name":"l","id":12}']))));
  return lines.join("\n");
}
