// The program of `fuzz/targets/msgpack.rs`: reads a value of MessagePack and writes it again.
import { hex, msgpack } from "rt:encoding";

/** What the bytes are the value of: `unknown` is no type that a generic function takes. */
interface Any {
  v: unknown;
}

/** The bytes before those of the value. */
const START = "81a176";

export function run(_form: string, text: string): string {
  let any: Any = { v: null };
  try {
    any = msgpack.decode<Any>(hex.decode(START + text));
  } catch (error) {
    return error instanceof SyntaxError ? `${error.code}` : "another error";
  }
  const out = msgpack.encode<Any>(any);
  const again = msgpack.encode<Any>(msgpack.decode<Any>(out)).toHex();
  return again === out.toHex() ? again.slice(START.length) : `written as another: ${again}`;
}
