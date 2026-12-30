// The values of a text with one in each line (026 FR-007): NDJSON, read and written as they are asked for.

import { notUtf8, parsed } from "./decode.ts";

/** White space of JSON alone. */
const BLANK = /^[ \t\r]*$/;
/** What a syntax error of the text of one line says of its place. */
const FIRST_LINE = "at line 1,";

function isBytes(
  source: ReadableStream<Uint8Array> | AsyncIterable<string>,
): source is ReadableStream<Uint8Array> {
  return source instanceof ReadableStream;
}

/** The values of the lines of `source`. */
export async function* valuesOf<T>(
  source: ReadableStream<Uint8Array> | AsyncIterable<string>,
): AsyncGenerator<T, void, void> {
  const chunks = isBytes(source) ? textsOf(source) : source;
  let line = 0;
  /** The start of a line whose end is in another chunk. */
  let open = "";
  for await (const chunk of chunks) {
    let start = 0;
    for (let end = chunk.indexOf("\n"); end >= 0; end = chunk.indexOf("\n", start)) {
      const text = open + chunk.slice(start, end);
      open = "";
      start = end + 1;
      line += 1;
      if (!BLANK.test(text)) {
        yield valueOfLine<T>(text, line);
      }
    }
    open += chunk.slice(start);
  }
  if (!BLANK.test(open)) {
    yield valueOfLine<T>(open, line + 1);
  }
}

/** The bytes of the line of each item. */
export async function* linesOf<T>(items: AsyncIterable<T> | Iterable<T>): AsyncGenerator<
  Uint8Array,
  void,
  void
> {
  const encoder = new TextEncoder();
  for await (const item of items) {
    yield encoder.encode(`${JSON.stringify(item)}\n`);
  }
}

/** The texts of the chunks of `source`, whose bytes are UTF-8. */
async function* textsOf(source: ReadableStream<Uint8Array>): AsyncGenerator<string, void, void> {
  const decoder = new TextDecoder("utf-8", { fatal: true });
  for await (const chunk of source) {
    yield decodedText(() => decoder.decode(chunk, { stream: true }));
  }
  yield decodedText(() => decoder.decode());
}

function decodedText(decode: () => string): string {
  try {
    return decode();
  } catch {
    throw notUtf8();
  }
}

/** The `T` that `text`, the line `line` of a source, writes. */
function valueOfLine<T>(text: string, line: number): T {
  try {
    return parsed<T>(text, undefined);
  } catch (error) {
    if (error instanceof SyntaxError) {
      error.message = error.message.replace(FIRST_LINE, `at line ${line},`);
    }
    throw error;
  }
}
