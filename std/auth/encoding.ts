// The encodings of tokens and of the secrets of authenticator apps.

import { Bytes } from "../bytes/bytes.ts";

const BASE64_URL = /^[A-Za-z0-9_-]*$/;
const BASE32 = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
const BITS_OF_BYTE = 8;
const BITS_OF_LETTER = 5;

/** The bytes of `text`, in base64url without padding; null for any other text, or for one that says the same bytes in
 * another way. */
export function fromBase64Url(text: string): Bytes | null {
  if (!BASE64_URL.test(text) || text.length % 4 === 1) {
    return null;
  }
  const bytes = Bytes.view(Uint8Array.fromBase64(text, { alphabet: "base64url" }));
  return bytes.toBase64(true) === text ? bytes : null;
}

/** `bytes` in base32 without padding (RFC 4648), as authenticator apps read a secret. */
export function toBase32(bytes: Bytes): string {
  let text = "";
  let held = 0;
  let bits = 0;
  for (const byte of bytes.asUint8Array()) {
    held = (held << BITS_OF_BYTE) | byte;
    bits += BITS_OF_BYTE;
    while (bits >= BITS_OF_LETTER) {
      bits -= BITS_OF_LETTER;
      text += BASE32.charAt((held >> bits) & 31);
    }
    held &= (1 << bits) - 1;
  }
  return bits === 0 ? text : text + BASE32.charAt((held << (BITS_OF_LETTER - bits)) & 31);
}
