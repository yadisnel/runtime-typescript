// The hashes and the ciphers of `rt:crypto` with a text of 1 MiB. It prints the nanoseconds of a byte in each round, and
// `crates/rt-crypto/examples/speed.rs` and `openssl.py` do the same work.
import { Bytes } from "rt:bytes";
import { env } from "rt:config";
import { aead, hash } from "rt:crypto";
import { i32 } from "rt:num";

const ROUNDS = 7;
const NANOSECONDS = 1_000_000;
const SIZE = 1_048_576;
const CALLS = 200;
const KEY_SIZE = 32;
const NONCE_SIZE = 12;

/** With `PARTS=100`, a run that measures nothing says whether everything goes well. */
const calls = CALLS / i32.parse(env.get("PARTS") ?? "1");

const text = Bytes.from(Uint8Array.from({ length: SIZE }, (_, place) => place * 31 % 251));
const key = Bytes.from(Uint8Array.from({ length: KEY_SIZE }, (_, place) => place));
const nonce = Bytes.from(Uint8Array.from({ length: NONCE_SIZE }, (_, place) => place));

function rounds(work: () => Bytes): number[] {
  const times: number[] = [];
  work();
  while (times.length < ROUNDS) {
    let made = 0;
    const begin = performance.now();
    for (let call = 0; call < calls; call += 1) {
      made += Number(work().length);
    }
    times.push((performance.now() - begin) * NANOSECONDS / calls / SIZE);
    if (made === 0) {
      throw new Error("The work gave nothing");
    }
  }
  return times;
}

const sha256 = rounds(() => hash.sha256(text));
const gcm = rounds(() => aead.encrypt("aes-256-gcm", key, text, { nonce }).ciphertext);
const chacha = rounds(() => aead.encrypt("chacha20-poly1305", key, text, { nonce }).ciphertext);
console.log(JSON.stringify({ sha256, gcm, chacha }));
