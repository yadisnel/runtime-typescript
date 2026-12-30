// The server of the tests for a browser (055 FR-010): the application that `testServer` has open, behind a port of this
// machine. Each connection has one request, as HTTP/1.1 allows (RFC 9112, section 9.6).

import { i64 } from "rt:num";

import { Bytes } from "../../bytes/bytes.ts";
import type { TcpListener, TcpStream } from "../../net/stream.ts";
import { listen } from "../../net/tcp.ts";
import type { TestServer } from "../server.ts";

const HEAD_END = Bytes.from("\r\n\r\n");
const CHUNK_END = Bytes.from("\r\n");
/** The most bytes of the head of a request. */
const LONGEST_HEAD: i64 = 262_144;
const WITHOUT_BODY = [204, 304];

/** What comes by a connection. */
class Input {
  readonly #stream: TcpStream;
  #left: Bytes = Bytes.empty();

  constructor(stream: TcpStream) {
    this.#stream = stream;
  }

  /** What there is until `mark`, without it; `null` when the connection ends first. */
  async until(mark: Bytes): Promise<Bytes | null> {
    let end = this.#left.indexOf(mark);
    while (end < 0) {
      if (this.#left.length > LONGEST_HEAD || !(await this.#more())) {
        return null;
      }
      end = this.#left.indexOf(mark);
    }
    const found = this.#left.slice(0, end);
    this.#left = this.#left.slice(end + mark.length);
    return found;
  }

  /** The next `count` bytes; `null` when the connection ends first. */
  async take(count: i64): Promise<Bytes | null> {
    const parts = [this.#left];
    let length = this.#left.length;
    while (length < count) {
      const part = await this.#stream.read();
      if (part === null) {
        return null;
      }
      parts.push(part);
      length += part.length;
    }
    const whole = Bytes.concat(parts);
    this.#left = whole.slice(count);
    return whole.slice(0, count);
  }

  async #more(): Promise<boolean> {
    const part = await this.#stream.read();
    if (part === null) {
      return false;
    }
    this.#left = Bytes.concat([this.#left, part]);
    return true;
  }
}

/** The body of a request in chunks (RFC 9112, section 7.1). */
async function chunked(input: Input): Promise<Bytes | null> {
  const parts: Bytes[] = [];
  while (true) {
    const line = await input.until(CHUNK_END);
    const size = line === null ? NaN : Number.parseInt(line.toText(), 16);
    if (Number.isNaN(size)) {
      return null;
    }
    const part = await input.take(i64(size));
    // Each chunk has an end of line after it, and so does the last one, which is empty.
    if (part === null || await input.until(CHUNK_END) === null) {
      return null;
    }
    if (size === 0) {
      return Bytes.concat(parts);
    }
    parts.push(part);
  }
}

async function bodyOf(headers: Headers, input: Input): Promise<Bytes | null> {
  if ((headers.get("transfer-encoding") ?? "").toLowerCase().includes("chunked")) {
    return await chunked(input);
  }
  const length = Number(headers.get("content-length") ?? "0");
  return await input.take(i64(Number.isInteger(length) ? length : 0));
}

function headOf(response: Response): string {
  const lines = [`HTTP/1.1 ${response.status} ${response.statusText}`];
  for (const [name, value] of response.headers) {
    if (!["connection", "content-length", "transfer-encoding"].includes(name)) {
      lines.push(`${name}: ${value}`);
    }
  }
  return [...lines, "connection: close"].join("\r\n");
}

async function send(stream: TcpStream, response: Response, hasBody: boolean): Promise<void> {
  const head = headOf(response);
  const { body } = response;
  if (!hasBody || WITHOUT_BODY.includes(response.status)) {
    await stream.write(`${head}\r\n\r\n`);
    return;
  }
  if (body === null) {
    await stream.write(`${head}\r\ncontent-length: 0\r\n\r\n`);
    return;
  }
  await stream.write(`${head}\r\ntransfer-encoding: chunked\r\n\r\n`);
  const reader = body.getReader();
  try {
    while (true) {
      const { done, value } = await reader.read();
      if (done) {
        break;
      }
      if (value !== undefined && value.length > 0) {
        await stream.write(`${value.length.toString(16)}\r\n`);
        await stream.write(value);
        await stream.write(CHUNK_END);
      }
    }
    await stream.write("0\r\n\r\n");
  } catch (error) {
    // The page went to another place, and what makes the answer has to know.
    await reader.cancel(error instanceof Error ? error : undefined);
  }
}

async function answer(stream: TcpStream, server: () => TestServer): Promise<void> {
  const input = new Input(stream);
  const head = await input.until(HEAD_END);
  if (head === null) {
    return;
  }
  const [first = "", ...lines] = head.toText().split("\r\n");
  const [method = "", target = ""] = first.split(" ");
  const headers = new Headers();
  for (const line of lines) {
    const colon = line.indexOf(":");
    headers.append(line.slice(0, colon), line.slice(colon + 1).trim());
  }
  const body = await bodyOf(headers, input);
  if (body === null) {
    return;
  }
  const url = new URL(target, `http://${headers.get("host") ?? "localhost"}`).href;
  const isRead = method === "GET" || method === "HEAD";
  const init: RequestInit = isRead
    ? { method, headers }
    : { method, headers, body: body.toUint8Array() };
  await send(stream, await server().fetch(url, init), method !== "HEAD");
}

/** The port that a browser asks. */
export class Host {
  readonly #listener: TcpListener;
  readonly #server: () => TestServer;
  /** What takes the connections, and what answers each one: both last as long as the process. */
  readonly #accepting: Promise<void>;
  readonly #answering = new Set<Promise<void>>();

  constructor(server: () => TestServer) {
    this.#server = server;
    this.#listener = listen("127.0.0.1", 0);
    this.#accepting = this.#accept();
  }

  /** The origin of its pages. A browser takes `localhost` as a safe place, as it does one with TLS. */
  get origin(): string {
    return `http://localhost:${this.#listener.localAddr.port}`;
  }

  /** Takes no more connections, and waits for the answers that are on their way. */
  async close(): Promise<void> {
    this.#listener.close();
    await this.#accepting;
    await Promise.all(this.#answering);
  }

  async #accept(): Promise<void> {
    for await (const stream of this.#listener) {
      this.#answering.add(this.#serve(stream));
    }
  }

  async #serve(stream: TcpStream): Promise<void> {
    // When the page closes the connection, or the test the server, the browser tells the page that there is no answer.
    await Promise.allSettled([answer(stream, this.#server)]);
    await stream.close();
  }
}
