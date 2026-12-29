// The text of a public key (RFC 7468).

import { Bytes } from "../bytes/bytes.ts";

const LINE = 64;

/** The PEM of the public key `hex`, in DER. */
export function pemOf(hex: string): string {
  const text = Bytes.view(Uint8Array.fromHex(hex)).toBase64();
  const lines: string[] = [];
  for (let at = 0; at < text.length; at += LINE) {
    lines.push(text.slice(at, at + LINE));
  }
  return `-----BEGIN PUBLIC KEY-----\n${lines.join("\n")}\n-----END PUBLIC KEY-----\n`;
}
