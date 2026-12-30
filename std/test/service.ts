// What a process of tests asks of `rt test`, one question for each connection (055 `contracts/api-test-process.md`).

import { i32 } from "rt:num";

import { Bytes } from "../bytes/bytes.ts";
import { environment } from "../cli/process.ts";
import { type JsonValue, valueOf } from "../json/value.ts";
import type { TcpStream } from "../net/stream.ts";
import { connect } from "../net/tcp.ts";
import { textAt } from "./found.ts";

/** Where `rt test` listens, and the word that it wants to hear: `127.0.0.1:4000/word`. */
const VARIABLE = "RT_TEST_SERVICE";
const LINE_END: u8 = 10;

/** The answers to a question. The connection is open while the process runs, or until `close`. */
class Asked {
  readonly #stream: TcpStream;
  #left: Bytes = Bytes.empty();

  constructor(stream: TcpStream) {
    this.#stream = stream;
  }

  /** The next answer, which is a line; `null` at the end. */
  async next(): Promise<JsonValue> {
    return valueOf(await this.#line() || "null");
  }

  async close(): Promise<void> {
    await this.#stream.close();
  }

  async #line(): Promise<string> {
    const parts: Bytes[] = [this.#left];
    let end = this.#left.indexOf(LINE_END);
    while (end < 0) {
      const part = await this.#stream.read();
      if (part === null) {
        this.#left = Bytes.empty();
        return Bytes.concat(parts).toText();
      }
      parts.push(part);
      end = part.indexOf(LINE_END);
    }
    const last = parts.pop() ?? Bytes.empty();
    this.#left = last.slice(end + 1);
    return Bytes.concat([...parts, last.slice(0, end)]).toText();
  }
}

/**
 * Asks `rt test` for something, and gives its first answer. `questionWith` writes the question with the word, and
 * `wrong` makes the error when there is no answer.
 */
export async function ask(
  questionWith: (word: string) => string,
  wrong: (message: string) => Error,
): Promise<[JsonValue, Asked]> {
  const [address = "", word = ""] = (environment().get(VARIABLE) ?? "").split("/");
  const [host = "", port = ""] = address.split(":");
  if (host === "" || word === "") {
    throw wrong("only `rt test` gives it to a test");
  }
  const stream = await connect(host, i32(Number(port)));
  await stream.write(`${questionWith(word)}\n`);
  const asked = new Asked(stream);
  const answer = await asked.next();
  const error = textAt(answer, "/error");
  if (error !== "" || textAt(answer, "/address") === "") {
    await asked.close();
    throw wrong(error || "`rt test` did not answer");
  }
  return [answer, asked];
}
