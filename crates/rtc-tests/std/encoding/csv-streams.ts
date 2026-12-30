// CSV by streams (027 FR-003): the rows are the same wherever the chunks are cut, and no row is read before it is asked for.

import { csv } from "rt:encoding";
import { ValidationError } from "rt:validate";

interface Item {
  id: i32;
  name: string;
  note?: string;
}

const TEXT =
  "\ufeffid,name,note\r\n1,Ñandú 🐦,\"a\r\nb\"\r\n\r\n2,\"B, \"\"C\"\"\",\r3,,\"\"\n4,last,x";

const lines: string[] = [];

/** The bytes of `text` in chunks of `size`. */
function cut(text: string, size: number): ReadableStream<Uint8Array> {
  const bytes = new TextEncoder().encode(text);
  let at = 0;
  return new ReadableStream<Uint8Array>({
    pull(controller) {
      if (at >= bytes.length) {
        controller.close();
        return;
      }
      controller.enqueue(bytes.slice(at, at + size));
      at += size;
    },
  });
}

async function all(text: string, size: number): Promise<string> {
  const rows: Item[] = [];
  try {
    for await (const row of csv.reader<Item>(cut(text, size))) {
      rows.push(row);
    }
  } catch (error) {
    if (error instanceof ValidationError) {
      return `${rows.length} rows, ${error.issues.map(({ path, code }) => `${path} ${code}`).join(", ")}`;
    }
    return `${rows.length} rows, ${error instanceof Error ? `${error.name} ${error.message}` : "another"}`;
  }
  return JSON.stringify(rows);
}

/** What every size of the chunks gives, which is one thing. */
async function anywhere(text: string): Promise<void> {
  const whole = await all(text, 1000);
  for (let size = 1; size < 24; size += 1) {
    const other = await all(text, size);
    if (other !== whole) {
      lines.push(`chunks of ${size}: ${other}`);
    }
  }
  lines.push(whole);
}

async function lazy(): Promise<void> {
  let given = 0;
  let isCancelled = false;
  const source = new ReadableStream<Uint8Array>(
    {
      pull(controller) {
        given += 1;
        controller.enqueue(new TextEncoder().encode(given === 1 ? "id,name\n" : `${given},a\n`));
      },
      cancel() {
        isCancelled = true;
      },
    },
    { highWaterMark: 0 },
  );
  for await (const { id } of csv.reader<Item>(source)) {
    lines.push(`row ${id} after ${given} chunks`);
    if (id === 3) {
      break;
    }
  }
  lines.push(`cancelled ${isCancelled}`);
}

async function written(rows: Item[], options?: { header: boolean }): Promise<void> {
  const source = new ReadableStream<Item>({
    start(controller) {
      for (const row of rows) {
        controller.enqueue(row);
      }
      controller.close();
    },
  });
  const text = await new Response(source.pipeThrough(csv.writer<Item>(options))).text();
  lines.push(`${JSON.stringify(text)} ${text === csv.stringify<Item>(rows, options)}`);
}

interface Measure {
  value: number;
}

async function unfit(): Promise<void> {
  const stream = csv.writer<Measure>();
  const writer = stream.writable.getWriter();
  const text = new Response(stream.readable).text();
  const [sent, read] = await Promise.allSettled([writer.write({ value: NaN }), text]);
  const shown = (result: { status: string; reason?: unknown }): string =>
    result.reason instanceof TypeError ? `${result.reason.code}` : result.status;
  lines.push(`${shown(sent)} ${shown(read)}`);
}

export async function run(): Promise<string> {
  await anywhere(TEXT);
  await anywhere("");
  await anywhere("\ufeff");
  await anywhere("\ufeffid,name\n1");
  await anywhere("id,name\n1,a\nx,b\ny,c\n");
  await anywhere("id,name\n1,a\n2\n");
  await anywhere("id,name\n1,a\n2,b\"c\n");
  await anywhere("id,name\n1,a\n2,\"b\"c\n");
  await anywhere("id,name\n1,a\n2,\"b\n");
  await lazy();
  await written([{ id: 1, name: "a\"b", note: "" }, { id: 2, name: "ñ" }]);
  await written([]);
  await written([], { header: false });
  await unfit();
  return lines.join("\n");
}
