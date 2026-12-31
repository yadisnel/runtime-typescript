// `keys`: PEM files and new keys of ECDSA and RSA.

import type { Bytes } from "../bytes/bytes.ts";
import { wholeOf } from "../bytes/native.ts";
import { Reader } from "../bytes/reader.ts";
import { numberIn, run, runApart } from "./call.ts";
import { CURVES } from "./curves.ts";
import type { Curve } from "./ecdsa.ts";
import { GENERATE_ECDSA, GENERATE_RSA, PARSE_PEM } from "./native.ts";

/** A pair of keys in PEM. */
export interface PemPair {
  privateKeyPem: string;
  publicKeyPem: string;
}

const PUBLIC_START = "-----BEGIN PUBLIC KEY-----";

/**
 * The blocks of `pem`, in order. The text outside them does not count.
 * @example
 * ```ts
 * const { publicKeyPem } = keys.generateEcdsa("p256");
 * const [block] = keys.parsePem(publicKeyPem);
 * console.log(block?.type); // PUBLIC KEY
 * ```
 */
export function parsePem(pem: string): { type: string; der: Bytes }[] {
  const reader = new Reader(run(PARSE_PEM, [pem]));
  const blocks: { type: string; der: Bytes }[] = [];
  while (reader.remaining > 0) {
    const type = reader.bytes(reader.u32le()).toText();
    blocks.push({ type, der: reader.bytes(reader.u32le()) });
  }
  return blocks;
}

/** The pair whose two texts come one after the other. */
function pairOf(both: Bytes): PemPair {
  const text = both.toText();
  const at = text.indexOf(PUBLIC_START);
  return { privateKeyPem: text.slice(0, at), publicKeyPem: text.slice(at) };
}

/**
 * A new pair of ECDSA keys, as PEM texts.
 * @example
 * ```ts
 * const pair = keys.generateEcdsa("p256");
 * console.log(pair.publicKeyPem.startsWith("-----BEGIN PUBLIC KEY-----")); // true
 * ```
 */
export function generateEcdsa(curve: Curve): PemPair {
  return pairOf(run(GENERATE_ECDSA, [], [numberIn(CURVES, curve)]));
}

/**
 * A new pair of RSA keys, as PEM texts.
 * @example
 * ```ts
 * const pair = await keys.generateRsa(2048);
 * console.log(pair.publicKeyPem.startsWith("-----BEGIN PUBLIC KEY-----")); // true
 * ```
 */
export async function generateRsa(bits: 2048 | 3072 | 4096): Promise<PemPair> {
  return pairOf(await runApart(GENERATE_RSA, [], [wholeOf(bits)]));
}
