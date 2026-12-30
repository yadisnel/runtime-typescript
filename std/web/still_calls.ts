// The pages that the build made, as the server has them. Its operations go on with the numbers of
// `served.ts`, and `crates/rt-std-http/src/still_calls.rs` says what each one takes.
import type { Call } from "../lang/calls.ts";
import type { Uint8Array } from "../lang/typed_arrays.ts";
import { streamOfBytes } from "./blob.ts";
import { Body } from "./body.ts";
import { bytesFrom } from "./call_bytes.ts";
import { Coding } from "./coding.ts";
import type { Served } from "./served.ts";

const CURRENT: i64 = 34;
const REPLACE: i64 = 35;
const SHELL: i64 = 36;
/** The place of the encoder in what the server says of a shell. */
const ENCODER: i64 = 1;
/** The place of the length in what the server says of a page, after that of the page itself. */
const LENGTH: i64 = 1;
/** The place of a page that comes with its bytes. */
const NOWHERE: i64 = -1;

export interface StillPage {
  /** The names and the values of its headers, one after the other. */
  readonly headers: string[];
  readonly body: Body;
}

/** What the server says of the page at `address`; `isRead` asks for its bytes too. Whoever asks ends the call. */
function asked(served: Served, address: string, isRead: boolean): Call {
  const call = served.call(CURRENT).text(address).flag(isRead);
  call.now();
  return call;
}

/** The page at `address` that this core serves now, or nothing when neither it nor the build has made one. */
export function currentPage(served: Served, address: string): StillPage | undefined {
  const call = asked(served, address, false);
  const place = call.numberAt(0);
  const length = call.numberAt(LENGTH);
  if (length === 0) {
    call.end();
    return undefined;
  }
  const headers = call.texts();
  const body = place === NOWHERE ? new Body(bytesFrom(call, length)) : new Body(null, undefined, {
        place: Number(place),
        length: Number(length),
        isCoded: true,
        open: () => {
          const read = asked(served, address, true);
          const bytes = bytesFrom(read, read.numberAt(LENGTH));
          read.end();
          return streamOfBytes(bytes);
        },
      });
  call.end();
  return { headers, body };
}

/** A shell as its client takes it. */
export interface OpenShell {
  readonly bytes: Uint8Array;
  /** The name of its coding, or an empty text. */
  readonly encoding: string;
  /** What encodes the rest of the answer. */
  readonly coding: Coding | undefined;
}

/** The shell at `address` for the request of `served`, whose policy lets run what it has. */
export function openShell(served: Served, address: string): OpenShell | undefined {
  const call = served.call(SHELL).text(address);
  call.now();
  const length = call.numberAt(0);
  const id = call.numberAt(ENCODER);
  const encoding = call.textAt(0);
  const open = length === 0
    ? undefined
    : { bytes: bytesFrom(call, length), encoding, coding: id === 0 ? undefined : Coding.begun(id) };
  call.end();
  return open;
}

export interface NewPage {
  readonly address: string;
  readonly headers: readonly string[];
  readonly html: string;
}

/** Makes this core serve `page`, whose own scripts and styles have the nonce `mark`. */
export async function replacePage(served: Served, page: NewPage, mark: string): Promise<void> {
  const { address, headers, html } = page;
  const call = served.call(REPLACE).text(address).text(mark).text(html);
  for (const text of headers) {
    call.text(text);
  }
  await call.start();
  const { hasFailed } = call;
  call.end();
  if (hasFailed) {
    throw new Error(`The server cannot keep the page \`${address}\``);
  }
}
