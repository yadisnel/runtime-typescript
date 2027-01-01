// A row of CSV that comes in many chunks: each one is read once, and not again with all of the row before it.
// @at-most: 1000000 encoding/csv_rows.ts

import { csv } from "rt:encoding";

interface Item {
  id: number;
  name: string;
}

const CHUNKS = 3_000;

/** `start`, `CHUNKS` times `chunk` and `end`, each one in a chunk of its own. */
function many(start: string, chunk: string, end: string): ReadableStream<Uint8Array> {
  const encoder = new TextEncoder();
  let at = -1;
  return new ReadableStream<Uint8Array>({
    pull(controller) {
      at += 1;
      controller.enqueue(encoder.encode(at === 0 ? start : at <= CHUNKS ? chunk : end));
      if (at > CHUNKS) {
        controller.close();
      }
    },
  });
}

async function told(source: ReadableStream<Uint8Array>, trim: boolean): Promise<string> {
  const rows: string[] = [];
  for await (const { id, name } of csv.reader<Item>(source, { trim })) {
    rows.push(`${id} ${name.length} ${name.slice(0, 3)}`);
  }
  return rows.join(", ");
}

export async function run(): Promise<string> {
  const start = "id,name\n1,";
  const lines = [
    // A quote that is written twice is one of the field.
    await told(many(`${start}"`, '""', '"\n2,b\n'), false),
    await told(many(start, "ab", "\n2,b\n"), false),
    await told(many(`${start}"a"`, "  ", "\n2,b"), true),
    await told(many(start, "  ", "a \n2,b"), true),
  ];
  return lines.join("\n");
}
