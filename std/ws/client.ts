// `ws.connect` (035 FR-001, FR-002, FR-006).
import { Bytes, bytesOver, partOfAny } from "../bytes/bytes.ts";
import {
  CLOSE_SOCKET,
  clientCall,
  LEAVE_SOCKET,
  NEXT_MESSAGE,
  SEND_MESSAGE,
} from "../http/client/calls.ts";
import { answered, doneNow, NONE, whole } from "../net/calls.ts";
import { NetError } from "../net/errors.ts";
import { type ConnectOptions, LOST, opened } from "./opening.ts";

/** What a message is, in the answer of a call. */
const TEXT = 0;
const BYTES = 1;

let made: (id: i64, protocol: string) => ClientSocket;

/**
 * A WebSocket that this program started.
 * @example
 * ```ts
 * async function echo(socket: ClientSocket): Promise<void> {
 *   await socket.send("hello");
 *   for await (const message of socket) {
 *     console.log(message.toString());
 *     break;
 *   }
 * }
 * ```
 */
export class ClientSocket {
  /** The protocol that the server chose, empty for none. */
  readonly protocol: string;
  readonly #id: i64;
  #isOver = false;

  static {
    made = (id, protocol) => new ClientSocket(id, protocol);
  }

  private constructor(id: i64, protocol: string) {
    this.#id = id;
    this.protocol = protocol;
  }

  /** Sends a message, and waits until the system takes it. */
  async send(data: string | Bytes | Uint8Array): Promise<void> {
    const call = clientCall(SEND_MESSAGE).number(this.#id);
    if (typeof data === "string") {
      call.flag(true).text(data);
    } else {
      call.flag(false).bytes(partOfAny(data));
    }
    (await answered(call)).end();
  }

  /** Ends the WebSocket and waits for the other side, for 5 seconds at most. Ending it twice does nothing. */
  async close(code?: i32, reason: string = ""): Promise<void> {
    if (this.#isOver) {
      return;
    }
    const given = code === undefined ? NONE : whole(code);
    (await answered(clientCall(CLOSE_SOCKET).number(this.#id).number(given).text(reason))).end();
  }

  async [Symbol.asyncDispose](): Promise<void> {
    await this.close();
  }

  /** The messages until the end. A connection that ends without a word throws a `NetError`. */
  async *[Symbol.asyncIterator](): AsyncGenerator<string | Bytes, void, unknown> {
    while (!this.#isOver) {
      const call = await answered(clientCall(NEXT_MESSAGE).number(this.#id));
      const kind = call.numberAt(0);
      if (kind === TEXT) {
        const text = call.textAt(0);
        call.end();
        yield text;
      } else if (kind === BYTES) {
        const length = call.numberAt(1);
        const data = length === 0
          ? Bytes.empty()
          : bytesOver({ bytes: call.bytesAt(0), start: 0, length });
        call.end();
        yield data;
      } else {
        const code = call.numberAt(1);
        call.end();
        this.#leave();
        if (code === LOST) {
          throw new NetError(
            "read ECONNRESET: the WebSocket ended without a word",
            "ECONNRESET",
            "read",
          );
        }
      }
    }
  }

  #leave(): void {
    if (!this.#isOver) {
      this.#isOver = true;
      doneNow(clientCall(LEAVE_SOCKET).number(this.#id));
    }
  }
}

function targetOf(url: string | URL): URL {
  const target = new URL(url);
  const isSocket = ["ws:", "wss:", "http:", "https:"].includes(target.protocol);
  if (!isSocket || target.hash !== "" || target.username !== "" || target.password !== "") {
    throw new SyntaxError(`${target.origin} is not the URL of a WebSocket`);
  }
  return target;
}

/**
 * Starts a WebSocket with a server.
 * @example
 * ```ts
 * async function listen(): Promise<void> {
 *   await using socket = await ws.connect("wss://example.com/prices");
 *   await socket.send("subscribe");
 * }
 * ```
 */
export async function connect(url: string | URL, options: ConnectOptions = {}): Promise<
  ClientSocket
> {
  const { id, protocol } = await opened(targetOf(url), options);
  return made(id, protocol);
}
