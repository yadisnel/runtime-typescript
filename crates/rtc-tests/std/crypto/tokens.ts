// `aead.seal` and `aead.open` (046 T003): a token opens with its key and its data, and no changed one opens.
import { Bytes } from "rt:bytes";
import { aead, CryptoError, random } from "rt:crypto";

const lines: string[] = [];

function show<T>(name: string, value: T): void {
  lines.push(`${name}: ${String(value)}`);
}

function thrown(action: () => void): string {
  try {
    action();
    return "nothing";
  } catch (error) {
    return error instanceof CryptoError ? `${error.name} ${error.code}: ${error.message}` : "other";
  }
}

const ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_.=";

/** How many of the tokens with one character changed open. */
function opened(key: Bytes, sealed: string): number {
  let count = 0;
  for (let at = 0; at < sealed.length; at += 1) {
    for (const other of ALPHABET) {
      if (sealed[at] !== other) {
        const changed = `${sealed.slice(0, at)}${other}${sealed.slice(at + 1)}`;
        count += thrown(() => aead.open(key, changed)) === "nothing" ? 1 : 0;
      }
    }
  }
  return count;
}

export function run(): string {
  const key = random.bytes(32);
  const aad = Bytes.from("user 7");
  show("round trip", aead.open(key, aead.seal(key, "x")).toText());
  show("text", aead.open(key, aead.seal(key, "año 😀", aad), aad).toText());
  show("empty", aead.open(key, aead.seal(key, "")).length);
  const bytes = random.bytes(1000);
  show("bytes", aead.open(key, aead.seal(key, bytes)).toHex() === bytes.toHex());
  const sealed = aead.seal(key, "session");
  show("form", /^v1\.[A-Za-z0-9_-]+$/.test(sealed));
  show("two of the same", aead.seal(key, "session") === sealed);
  show("changed tokens that open", opened(key, sealed));
  show("cut", thrown(() => aead.open(key, sealed.slice(0, -1))));
  show("empty token", thrown(() => aead.open(key, "")));
  show("other data", thrown(() => aead.open(key, sealed, aad)));
  show("without its data", thrown(() => aead.open(key, aead.seal(key, "x", aad))));
  show("other key", thrown(() => aead.open(random.bytes(32), sealed)));
  show("short key", thrown(() => aead.seal(random.bytes(16), "x")));
  show("short key to open", thrown(() => aead.open(random.bytes(31), sealed)));
  return lines.join("\n");
}
