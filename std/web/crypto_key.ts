// `CryptoKey` and the parameters of the algorithms (021 FR-009).
import type { Uint8Array } from "../lang/typed_arrays.ts";
import type { BufferSource, Part } from "./crypto_call.ts";
import { DOMException } from "./dom_exception.ts";

/** Whether a `CryptoKey` is secret, or which one of a pair it is. */
export type KeyType = "private" | "public" | "secret";
/** What a `CryptoKey` may be used for. */
export type KeyUsage =
  | "decrypt"
  | "deriveBits"
  | "deriveKey"
  | "encrypt"
  | "sign"
  | "unwrapKey"
  | "verify"
  | "wrapKey";

/** The usages in the order in which a key lists them. */
const USAGES: readonly KeyUsage[] = [
  "encrypt",
  "decrypt",
  "sign",
  "verify",
  "deriveKey",
  "deriveBits",
  "wrapKey",
  "unwrapKey",
];

export interface HashName {
  name: string;
}

/** What a key says of its algorithm: the fields of `RsaHashedKeyAlgorithm`, `EcKeyAlgorithm` and the others. */
export interface KeyAlgorithm {
  hash?: HashName;
  length?: number;
  modulusLength?: number;
  name: string;
  namedCurve?: string;
  publicExponent?: Uint8Array;
}

/** What the program gives with the name of an algorithm: the fields of `AesGcmParams`, `HkdfParams` and the others. */
export interface AlgorithmParams {
  additionalData?: BufferSource;
  counter?: BufferSource;
  hash?: string | HashName;
  info?: BufferSource;
  iterations?: number;
  iv?: BufferSource;
  label?: BufferSource;
  length?: number;
  modulusLength?: number;
  name: string;
  namedCurve?: string;
  public?: CryptoKey;
  publicExponent?: Uint8Array;
  salt?: BufferSource;
  saltLength?: number;
  tagLength?: number;
}

/** An algorithm of Web Crypto, by its name or with its parameters. */
export type AlgorithmIdentifier = string | AlgorithmParams;

/** A private key and its public one. */
export interface CryptoKeyPair {
  privateKey: CryptoKey;
  publicKey: CryptoKey;
}

/**
 * A key of `crypto.subtle`, with what it may be used for.
 * @example
 * ```ts
 * const key = await crypto.subtle.generateKey("Ed25519", true, ["sign", "verify"]);
 * console.log(key instanceof CryptoKey); // false
 * ```
 */
export class CryptoKey {
  /** What the runtime needs of the key. */
  readonly #material: Part;

  constructor(
    readonly type: KeyType,
    readonly extractable: boolean,
    readonly algorithm: KeyAlgorithm,
    readonly usages: KeyUsage[],
    material: Part,
  ) {
    this.#material = material;
  }

  get [Symbol.toStringTag](): string {
    return "CryptoKey";
  }

  /** No program can name this member. */
  material$(): Part {
    return this.#material;
  }
}

export function dataError(message: string): DOMException {
  return new DOMException(message, "DataError");
}

export function invalidAccess(message: string): DOMException {
  return new DOMException(message, "InvalidAccessError");
}

export function notSupported(message: string): DOMException {
  return new DOMException(message, "NotSupportedError");
}

export function operationError(message: string): DOMException {
  return new DOMException(message, "OperationError");
}

export function syntaxError(message: string): DOMException {
  return new DOMException(message, "SyntaxError");
}

/** `value`, which the algorithm asks for. */
export function required<T>(value: T | undefined, name: string): T {
  if (value === undefined) {
    const error = new TypeError(`The algorithm needs '${name}'`);
    error.code = "ERR_INVALID_ARG_VALUE";
    throw error;
  }
  return value;
}

/** The capital letters of ASCII in small ones. `toLowerCase` also makes a `k` of the sign of the kelvin. */
function lowered(name: string): string {
  return name.replace(/[A-Z]/g, (letter) => letter.toLowerCase());
}

/** The parameters of `identifier`, with the name as `allowed` writes it. */
export function chosen(
  identifier: AlgorithmIdentifier,
  allowed: readonly string[],
): AlgorithmParams {
  const params: AlgorithmParams = typeof identifier === "string"
    ? { name: identifier }
    : identifier;
  const wanted = lowered(params.name);
  const name = allowed.find((known) => lowered(known) === wanted);
  if (name === undefined) {
    throw notSupported(`The operation has no algorithm '${params.name}'`);
  }
  return { ...params, name };
}

export const HASHES: readonly string[] = ["SHA-1", "SHA-256", "SHA-384", "SHA-512"];

/** The name of the hash that `params` ask for. */
export function hashOf(params: AlgorithmParams): string {
  return chosen(required(params.hash, "hash"), HASHES).name;
}

/** The number of the hash `name` in the runtime. */
export function hashNumber(name: string | undefined): number {
  return name === undefined ? 0 : HASHES.indexOf(name);
}

/** The usages of a new key, which are of `allowed`, once each. */
export function usagesOf(given: Iterable<KeyUsage>, allowed: readonly KeyUsage[]): KeyUsage[] {
  const wanted = new Set<KeyUsage>(given);
  for (const usage of wanted) {
    if (!USAGES.includes(usage)) {
      const error = new TypeError(`A key has no usage '${usage}'`);
      error.code = "ERR_INVALID_ARG_VALUE";
      throw error;
    }
    if (!allowed.includes(usage)) {
      throw syntaxError(`The key cannot have the usage '${usage}'`);
    }
  }
  return USAGES.filter((usage) => wanted.has(usage));
}
