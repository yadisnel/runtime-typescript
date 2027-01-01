// `WebSocket` of the WebSockets standard, over the calls of `ws.connect`.
import { Bytes, bytesOver, partOfAny } from "../bytes/bytes.ts";
import { bytesInText } from "../bytes/native.ts";
import {
  CLOSE_SOCKET,
  clientCall,
  LEAVE_SOCKET,
  NEXT_MESSAGE,
  SEND_MESSAGE,
} from "../http/client/calls.ts";
import type { Call } from "../lang/calls.ts";
import { retyped } from "../lang/native.ts";
import type { Uint8Array as Octets } from "../lang/typed_arrays.ts";
import { answered, doneNow, NONE } from "../net/calls.ts";
import { numberOf, wholeOf } from "../net/native.ts";
import { fire, Handler } from "../net/targets.ts";
import type { Blob as Own } from "../web/blob.ts";
import { unattended } from "../web/unattended.ts";
import { checkedProtocols, LOST, type Opened, opened } from "./opening.ts";

/** What a message of bytes comes as. */
type BinaryType = "arraybuffer" | "blob";
type Message = string | ArrayBuffer | Blob;

const NORMAL = 1000;
const FIRST_OF_PROGRAM = 3000;
const LAST_OF_PROGRAM = 4999;
const MOST_OF_REASON: i64 = 123;

/** What a message is, in the answer of a call. */
const TEXT = 0;
const BYTES = 1;

/** The bytes of a message, in a buffer of their own. */
function bufferOf(call: Call): ArrayBuffer {
  const length = call.numberAt(1);
  const bytes = length === 0
    ? Bytes.empty()
    : bytesOver({ bytes: call.bytesAt(0), start: 0, length });
  return retyped<ArrayBufferLike, ArrayBuffer>(bytes.toUint8Array().buffer);
}

/** What `send` was given, a text or its bytes. */
function contentOf(data: string | ArrayBuffer | ArrayBufferView | Blob): string | Uint8Array {
  if (typeof data === "string") {
    return data;
  }
  if (data instanceof Blob) {
    return retyped<Octets, Uint8Array>(retyped<Blob, Own>(data).bytes$());
  }
  if (data instanceof ArrayBuffer) {
    return new Uint8Array(data);
  }
  // An object with the members of a view that is none goes as its text, as the standard says.
  const object: unknown = data;
  return ArrayBuffer.isView(data)
    ? new Uint8Array(data.buffer, data.byteOffset, data.byteLength)
    : String(object);
}

/** The URL that a WebSocket connects to. */
function urlOf(given: string | URL): URL {
  const url = URL.parse(given);
  if (url === null) {
    throw new DOMException(`${given} is not a URL`, "SyntaxError");
  }
  if (url.protocol === "http:" || url.protocol === "https:") {
    url.protocol = url.protocol === "http:" ? "ws:" : "wss:";
  }
  if (url.protocol !== "ws:" && url.protocol !== "wss:") {
    throw new DOMException(`A WebSocket does not take the scheme ${url.protocol}`, "SyntaxError");
  }
  if (url.hash !== "" || url.href.endsWith("#")) {
    throw new DOMException("The URL of a WebSocket has no fragment", "SyntaxError");
  }
  return url;
}

function protocolsOf(given: string | string[]): string[] {
  try {
    return checkedProtocols(typeof given === "string" ? [given] : given);
  } catch (error) {
    throw error instanceof SyntaxError ? new DOMException(error.message, "SyntaxError") : error;
  }
}

/** Throws when a program may not end a WebSocket with this code and this reason. */
function checkEnd(code: number | undefined, reason: string): void {
  const isOfProgram =
    code === undefined ||
    code === NORMAL ||
    (Number.isInteger(code) && code >= FIRST_OF_PROGRAM && code <= LAST_OF_PROGRAM);
  if (!isOfProgram) {
    throw new DOMException(
      `The code of the end is ${NORMAL} or from ${FIRST_OF_PROGRAM} to ${LAST_OF_PROGRAM}`,
      "InvalidAccessError",
    );
  }
  if (bytesInText(reason) > MOST_OF_REASON) {
    throw new DOMException(`The reason has more than ${MOST_OF_REASON} bytes`, "SyntaxError");
  }
}

/**
 * The client of WebSocket that browsers have.
 * @example
 * ```ts
 * function listen(url: string): WebSocket {
 *   const socket = new WebSocket(url);
 *   socket.onmessage = (event) => console.log(event.data);
 *   return socket;
 * }
 * ```
 */
export class WebSocket extends EventTarget {
  static readonly CONNECTING = 0;
  static readonly OPEN = 1;
  static readonly CLOSING = 2;
  static readonly CLOSED = 3;
  readonly CONNECTING = 0;
  readonly OPEN = 1;
  readonly CLOSING = 2;
  readonly CLOSED = 3;

  readonly #url: URL;
  readonly #attempt = new AbortController();
  readonly #onopen: Handler<Event> = new Handler<Event>(this, "open");
  readonly #onmessage: Handler<MessageEvent<Message>> = new Handler<MessageEvent<Message>>(
    this,
    "message",
  );
  readonly #onerror: Handler<Event> = new Handler<Event>(this, "error");
  readonly #onclose: Handler<CloseEvent> = new Handler<CloseEvent>(this, "close");
  #binaryType: BinaryType = "blob";
  #state = 0;
  #buffered = 0;
  #open: Opened = { id: NONE, protocol: "", extensions: "" };

  constructor(url: string | URL, protocols: string | string[] = []) {
    super();
    this.#url = urlOf(url);
    unattended(this.#run(protocolsOf(protocols)));
  }

  get [Symbol.toStringTag](): string {
    return "WebSocket";
  }

  get url(): string {
    return this.#url.href;
  }

  get readyState(): number {
    return this.#state;
  }

  /** The bytes that the program sent and the system has not taken. */
  get bufferedAmount(): number {
    return this.#buffered;
  }

  get protocol(): string {
    return this.#open.protocol;
  }

  get extensions(): string {
    return this.#open.extensions;
  }

  get binaryType(): BinaryType {
    return this.#binaryType;
  }

  set binaryType(type: BinaryType) {
    this.#binaryType = type;
  }

  get onopen(): ((event: Event) => void) | null {
    return this.#onopen.given;
  }

  set onopen(handler: ((event: Event) => void) | null) {
    this.#onopen.given = handler;
  }

  get onmessage(): ((event: MessageEvent<Message>) => void) | null {
    return this.#onmessage.given;
  }

  set onmessage(handler: ((event: MessageEvent<Message>) => void) | null) {
    this.#onmessage.given = handler;
  }

  get onerror(): ((event: Event) => void) | null {
    return this.#onerror.given;
  }

  set onerror(handler: ((event: Event) => void) | null) {
    this.#onerror.given = handler;
  }

  get onclose(): ((event: CloseEvent) => void) | null {
    return this.#onclose.given;
  }

  set onclose(handler: ((event: CloseEvent) => void) | null) {
    this.#onclose.given = handler;
  }

  send(data: string | ArrayBuffer | ArrayBufferView | Blob): void {
    if (this.#state === WebSocket.CONNECTING) {
      throw new DOMException("The WebSocket is still connecting", "InvalidStateError");
    }
    const content = contentOf(data);
    const size = numberOf(
      typeof content === "string" ? bytesInText(content) : partOfAny(content).length,
    );
    this.#buffered += size;
    // What is sent after the end counts and goes nowhere, as the standard says.
    if (this.#state === WebSocket.OPEN) {
      unattended(this.#deliver(content, size));
    }
  }

  close(code?: number, reason: string = ""): void {
    checkEnd(code, reason);
    if (this.#state >= WebSocket.CLOSING) {
      return;
    }
    const isOpen = this.#state === WebSocket.OPEN;
    this.#state = WebSocket.CLOSING;
    if (isOpen) {
      // A reason goes with a code.
      const given = code ?? (reason === "" ? undefined : NORMAL);
      unattended(this.#end(given === undefined ? NONE : wholeOf(given), reason));
    } else {
      this.#attempt.abort();
    }
  }

  async #deliver(data: string | Uint8Array, size: number): Promise<void> {
    const call = clientCall(SEND_MESSAGE).number(this.#open.id);
    if (typeof data === "string") {
      call.flag(true).text(data);
    } else {
      call.flag(false).bytes(partOfAny(data));
    }
    // A connection that ended says so to whoever reads its messages.
    await call.start();
    if (!call.hasFailed) {
      this.#buffered -= size;
    }
    call.end();
  }

  async #end(code: i64, reason: string): Promise<void> {
    const call = clientCall(CLOSE_SOCKET).number(this.#open.id).number(code).text(reason);
    await call.start();
    call.end();
  }

  /** The life of the WebSocket, from its connection to its end. */
  async #run(protocols: string[]): Promise<void> {
    try {
      this.#open = await opened(this.#url, { protocols, signal: this.#attempt.signal });
    } catch {
      this.#over(LOST, "");
      return;
    }
    if (this.#state === WebSocket.CONNECTING) {
      this.#state = WebSocket.OPEN;
      fire(this, new Event("open"));
    } else {
      unattended(this.#end(NONE, ""));
    }
    await this.#read();
  }

  async #read(): Promise<void> {
    const { id } = this.#open;
    while (true) {
      const call = await answered(clientCall(NEXT_MESSAGE).number(id));
      const kind = call.numberAt(0);
      if (kind !== TEXT && kind !== BYTES) {
        const code = numberOf(call.numberAt(1));
        const reason = call.textAt(0);
        call.end();
        doneNow(clientCall(LEAVE_SOCKET).number(id));
        this.#over(code, reason);
        return;
      }
      const data = kind === TEXT ? call.textAt(0) : this.#bytesOf(call);
      call.end();
      if (this.#state === WebSocket.OPEN) {
        fire(this, new MessageEvent<Message>("message", { data, origin: this.#url.origin }));
      }
    }
  }

  /** A message of bytes, as `binaryType` says when it comes. */
  #bytesOf(call: Call): ArrayBuffer | Blob {
    const buffer = bufferOf(call);
    return this.#binaryType === "blob" ? new Blob([buffer]) : buffer;
  }

  #over(code: number, reason: string): void {
    this.#state = WebSocket.CLOSED;
    const wasClean = code !== LOST;
    if (!wasClean) {
      fire(this, new Event("error"));
    }
    fire(this, new CloseEvent("close", { code, reason, wasClean }));
  }
}
