// `crypto.subtle` (021 FR-009), as the W3C Web Cryptography API says. An operation reads its data before its first
// `await`, so the program may write in it after the call.
import { ArrayBuffer } from "../lang/array_buffer.ts";
import { DataView } from "../lang/data_view.ts";
import type { Uint8Array } from "../lang/typed_arrays.ts";
import {
  AES_DECRYPT,
  AES_ENCRYPT,
  AGREE,
  type BufferSource,
  DIGEST,
  fieldsOf,
  GENERATE,
  HKDF,
  HMAC_SIGN,
  HMAC_VERIFY,
  noBytes,
  type Part,
  partOf,
  partOfText,
  PBKDF2,
  randomPart,
  RSA_DECRYPT,
  RSA_ENCRYPT,
  run,
  runApart,
  SIGN,
  VERIFY,
} from "./crypto_call.ts";
import {
  algorithmOf,
  checkExport,
  exportedPart,
  importedKey,
  isAes,
  type JsonWebKey,
  jwkFrom,
  type KeyFormat,
  kindOf,
  RSA,
  secretAlgorithm,
  usagesFor,
} from "./crypto_format.ts";
import {
  type AlgorithmIdentifier,
  type AlgorithmParams,
  chosen,
  CryptoKey,
  type CryptoKeyPair,
  dataError,
  HASHES,
  hashNumber,
  hashOf,
  invalidAccess,
  type KeyUsage,
  operationError,
  required,
  syntaxError,
  usagesOf,
} from "./crypto_key.ts";

const CIPHERS = ["AES-CBC", "AES-CTR", "AES-GCM", "RSA-OAEP"];
const WRAPS = ["AES-CBC", "AES-CTR", "AES-GCM", "AES-KW", "RSA-OAEP"];
const SIGNATURES = ["ECDSA", "Ed25519", "HMAC", "RSA-PSS", "RSASSA-PKCS1-v1_5"];
const DERIVATIONS = ["ECDH", "HKDF", "PBKDF2", "X25519"];
const GENERATED = [...SIGNATURES, ...WRAPS, "ECDH", "X25519"];
const IMPORTED = [...GENERATED, "HKDF", "PBKDF2"];

/** The modes of AES by their number in the runtime. */
const MODES = ["AES-CBC", "AES-CTR", "AES-GCM", "AES-KW"];
const AES_BITS = [128, 192, 256];
const RSA_BITS = [2048, 3072, 4096];
const TAG_BITS = 128;

/** The parameters of `algorithm` for `key`, which has to be of it and to have the usage `usage`. */
function paramsFor(
  algorithm: AlgorithmIdentifier,
  allowed: readonly string[],
  key: CryptoKey,
  usage: KeyUsage,
): AlgorithmParams {
  const params = chosen(algorithm, allowed);
  if (key.algorithm.name !== params.name) {
    throw invalidAccess(`The key is not of ${params.name}`);
  }
  if (!key.usages.includes(usage)) {
    throw invalidAccess(`The key has no usage '${usage}'`);
  }
  return params;
}

function checkType(key: CryptoKey, type: "private" | "public"): void {
  if (key.type !== type) {
    throw invalidAccess(`The operation takes a ${type} key`);
  }
}

function optional(source: BufferSource | undefined): Part {
  return source === undefined ? noBytes() : partOf(source);
}

/** The numbers of a signature that is no HMAC. */
function signatureNumbers(params: AlgorithmParams, key: CryptoKey): number[] {
  const { algorithm } = key;
  const hash = params.name === "ECDSA" ? hashOf(params) : algorithm.hash?.name;
  const isPss = params.name === "RSA-PSS";
  const salt = isPss ? required(params.saltLength, "saltLength") : 0;
  return [kindOf(algorithm), hashNumber(hash), isPss ? 1 : 0, salt];
}

/** What AES asks for beside the key and the data: its vector or counter, and its number. */
function vectorOf(params: AlgorithmParams): [Part, number] {
  switch (params.name) {
    case "AES-CBC":
      return [partOf(required(params.iv, "iv")), 0];
    case "AES-CTR":
      return [partOf(required(params.counter, "counter")), required(params.length, "length")];
    case "AES-GCM":
      return [partOf(required(params.iv, "iv")), params.tagLength ?? TAG_BITS];
    default:
      return [noBytes(), 0];
  }
}

/** The data after a cipher, which encrypts it or not. */
function ciphered(params: AlgorithmParams, key: CryptoKey, data: Part, encrypts: boolean): Part {
  const material = key.material$();
  if (params.name === "RSA-OAEP") {
    checkType(key, encrypts ? "public" : "private");
    const hash = hashNumber(key.algorithm.hash?.name);
    return run(
      encrypts ? RSA_ENCRYPT : RSA_DECRYPT,
      [material, data, optional(params.label)],
      [hash],
    );
  }
  const [vector, number] = vectorOf(params);
  const parts = [material, vector, data, optional(params.additionalData)];
  return run(encrypts ? AES_ENCRYPT : AES_DECRYPT, parts, [MODES.indexOf(params.name), number]);
}

/** The first `length` bits of `secret`. */
function firstBits(secret: Part, length: number | null): ArrayBuffer {
  const bits = length ?? secret.length * 8;
  if (bits > secret.length * 8) {
    throw operationError("The shared secret has fewer bits");
  }
  const buffer = secret.slice(0, Math.ceil(bits / 8)).toBuffer();
  const extra = bits % 8;
  if (extra !== 0) {
    const last = new DataView(buffer, buffer.byteLength - 1);
    last.setUint8(0, last.getUint8(0) & (0xff00 >> extra));
  }
  return buffer;
}

function agreed(params: AlgorithmParams, key: CryptoKey, length: number | null): ArrayBuffer {
  checkType(key, "private");
  const other = required(params.public, "public");
  checkType(other, "public");
  const { name, namedCurve } = key.algorithm;
  if (other.algorithm.name !== name || other.algorithm.namedCurve !== namedCurve) {
    throw invalidAccess("The two keys are not of the same algorithm");
  }
  const secret = run(AGREE, [key.material$(), other.material$()], [kindOf(key.algorithm)]);
  return firstBits(secret, length);
}

/** `length` bits from `key`. */
async function derived(params: AlgorithmParams, key: CryptoKey, length: number | null): Promise<
  ArrayBuffer
> {
  if (params.name === "ECDH" || params.name === "X25519") {
    return agreed(params, key, length);
  }
  const hash = hashNumber(hashOf(params));
  const salt = partOf(required(params.salt, "salt"));
  if (length === null || length % 8 !== 0) {
    throw operationError("The derivation gives a whole number of bytes");
  }
  const size = length / 8;
  if (params.name === "HKDF") {
    const info = partOf(required(params.info, "info"));
    return run(HKDF, [key.material$(), salt, info], [hash, size]).toBuffer();
  }
  const iterations = required(params.iterations, "iterations");
  const made = await runApart(PBKDF2, [key.material$(), salt], [hash, iterations, size]);
  return made.toBuffer();
}

/** How many bits a new secret key of `params` has; none for one that takes any number. */
function lengthOf(params: AlgorithmParams): number | null {
  if (params.name === "HMAC") {
    const isLong = hashNumber(hashOf(params)) >= HASHES.indexOf("SHA-384");
    const bits = params.length ?? (isLong ? 1024 : 512);
    if (bits === 0) {
      throw operationError("A key of HMAC has some bit");
    }
    return bits;
  }
  if (!isAes(params.name)) {
    return null;
  }
  const length = required(params.length, "length");
  if (!AES_BITS.includes(length)) {
    throw operationError("A key of AES has 128, 192 or 256 bits");
  }
  return length;
}

function isCommonExponent(exponent: Uint8Array): boolean {
  return exponent.reduce((sum, byte) => sum * 256 + byte, 0) === 65_537;
}

/** How many bits the new key of `params` has, 0 for one that is not of RSA. */
function modulusBits(params: AlgorithmParams): number {
  if (kindOf(params) !== RSA) {
    return 0;
  }
  const bits = required(params.modulusLength, "modulusLength");
  const exponent = required(params.publicExponent, "publicExponent");
  hashOf(params);
  if (!RSA_BITS.includes(bits) || !isCommonExponent(exponent)) {
    throw operationError("A new key of RSA has 2048, 3072 or 4096 bits and the exponent 65537");
  }
  return bits;
}

async function generatedPair(
  params: AlgorithmParams,
  isExtractable: boolean,
  given: Iterable<KeyUsage>,
): Promise<CryptoKeyPair> {
  const { name } = params;
  const [ofPublic, ofPrivate] = [usagesFor(name, "public"), usagesFor(name, "private")];
  const usages = usagesOf(given, [...ofPublic, ...ofPrivate]);
  const kind = kindOf(params);
  const numbers = [kind, modulusBits(params)];
  const privateUsages = usages.filter((usage) => ofPrivate.includes(usage));
  if (privateUsages.length === 0) {
    throw syntaxError("The private key has no usage");
  }
  const made = kind === RSA ? await runApart(GENERATE, [], numbers) : run(GENERATE, [], numbers);
  const [secret, open] = fieldsOf(made);
  if (secret === undefined || open === undefined) {
    throw operationError("The system made no key");
  }
  const algorithm = algorithmOf(params, open, "public");
  const publicUsages = usages.filter((usage) => ofPublic.includes(usage));
  return {
    privateKey: new CryptoKey("private", isExtractable, algorithm, privateUsages, secret),
    publicKey: new CryptoKey("public", true, algorithm, publicUsages, open),
  };
}

function generatedSecret(
  params: AlgorithmParams,
  isExtractable: boolean,
  given: Iterable<KeyUsage>,
): CryptoKey {
  const usages = usagesOf(given, usagesFor(params.name, "secret"));
  const bits = lengthOf(params) ?? 0;
  if (usages.length === 0) {
    throw syntaxError("The key has no usage");
  }
  const algorithm = secretAlgorithm(params, bits);
  return new CryptoKey("secret", isExtractable, algorithm, usages, randomPart(Math.ceil(bits / 8)));
}

function isJwk(value: unknown): value is JsonWebKey {
  return typeof value === "object" && value !== null;
}

/** The JSON Web Key in the text `text`. */
function parsedJwk(text: string): JsonWebKey {
  try {
    const value: unknown = JSON.parse(text);
    if (isJwk(value)) {
      return value;
    }
  } catch (error) {
    throw dataError(error instanceof Error ? error.message : "The key is no JSON");
  }
  throw dataError("The key is no JSON Web Key");
}

/**
 * Encrypts, signs and derives keys as browsers do.
 * @example
 * ```ts
 * const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode("hello"));
 * console.log(digest.byteLength); // 32
 * ```
 */
export class SubtleCrypto {
  get [Symbol.toStringTag](): string {
    return "SubtleCrypto";
  }

  async digest(algorithm: AlgorithmIdentifier, data: BufferSource): Promise<ArrayBuffer> {
    const { name } = chosen(algorithm, HASHES);
    return run(DIGEST, [partOf(data)], [hashNumber(name)]).toBuffer();
  }

  async sign(algorithm: AlgorithmIdentifier, key: CryptoKey, data: BufferSource): Promise<
    ArrayBuffer
  > {
    const params = paramsFor(algorithm, SIGNATURES, key, "sign");
    const parts = [key.material$(), partOf(data)];
    if (params.name === "HMAC") {
      return run(HMAC_SIGN, parts, [hashNumber(key.algorithm.hash?.name)]).toBuffer();
    }
    return run(SIGN, parts, signatureNumbers(params, key)).toBuffer();
  }

  async verify(
    algorithm: AlgorithmIdentifier,
    key: CryptoKey,
    signature: BufferSource,
    data: BufferSource,
  ): Promise<boolean> {
    const params = paramsFor(algorithm, SIGNATURES, key, "verify");
    const parts = [key.material$(), partOf(data), partOf(signature)];
    const answer = params.name === "HMAC"
      ? run(HMAC_VERIFY, parts, [hashNumber(key.algorithm.hash?.name)])
      : run(VERIFY, parts, signatureNumbers(params, key));
    return answer.at(0) === 1;
  }

  async encrypt(algorithm: AlgorithmIdentifier, key: CryptoKey, data: BufferSource): Promise<
    ArrayBuffer
  > {
    const params = paramsFor(algorithm, CIPHERS, key, "encrypt");
    return ciphered(params, key, partOf(data), true).toBuffer();
  }

  async decrypt(algorithm: AlgorithmIdentifier, key: CryptoKey, data: BufferSource): Promise<
    ArrayBuffer
  > {
    const params = paramsFor(algorithm, CIPHERS, key, "decrypt");
    return ciphered(params, key, partOf(data), false).toBuffer();
  }

  async deriveBits(
    algorithm: AlgorithmIdentifier,
    baseKey: CryptoKey,
    length: number | null = null,
  ): Promise<ArrayBuffer> {
    return derived(paramsFor(algorithm, DERIVATIONS, baseKey, "deriveBits"), baseKey, length);
  }

  async deriveKey(
    algorithm: AlgorithmIdentifier,
    baseKey: CryptoKey,
    derivedKeyType: AlgorithmIdentifier,
    extractable: boolean,
    keyUsages: Iterable<KeyUsage>,
  ): Promise<CryptoKey> {
    const type = chosen(derivedKeyType, IMPORTED);
    const params = paramsFor(algorithm, DERIVATIONS, baseKey, "deriveKey");
    const secret = await derived(params, baseKey, lengthOf(type));
    return importedKey("raw", secret, type, extractable, keyUsages);
  }

  async generateKey(
    algorithm: AlgorithmIdentifier,
    extractable: boolean,
    keyUsages: Iterable<KeyUsage>,
  ): Promise<CryptoKey | CryptoKeyPair> {
    const params = chosen(algorithm, GENERATED);
    return params.name === "HMAC" || isAes(params.name)
      ? generatedSecret(params, extractable, keyUsages)
      : generatedPair(params, extractable, keyUsages);
  }

  async importKey(
    format: KeyFormat,
    keyData: BufferSource | JsonWebKey,
    algorithm: AlgorithmIdentifier,
    extractable: boolean,
    keyUsages: Iterable<KeyUsage>,
  ): Promise<CryptoKey> {
    return importedKey(format, keyData, chosen(algorithm, IMPORTED), extractable, keyUsages);
  }

  async exportKey(format: KeyFormat, key: CryptoKey): Promise<ArrayBuffer | JsonWebKey> {
    checkExport(key);
    return format === "jwk" ? jwkFrom(key) : exportedPart(format, key).toBuffer();
  }

  async wrapKey(
    format: KeyFormat,
    key: CryptoKey,
    wrappingKey: CryptoKey,
    wrapAlgorithm: AlgorithmIdentifier,
  ): Promise<ArrayBuffer> {
    const params = paramsFor(wrapAlgorithm, WRAPS, wrappingKey, "wrapKey");
    checkExport(key);
    const data = format === "jwk"
      ? partOfText(JSON.stringify(jwkFrom(key)))
      : exportedPart(format, key);
    return ciphered(params, wrappingKey, data, true).toBuffer();
  }

  async unwrapKey(
    format: KeyFormat,
    wrappedKey: BufferSource,
    unwrappingKey: CryptoKey,
    unwrapAlgorithm: AlgorithmIdentifier,
    unwrappedKeyAlgorithm: AlgorithmIdentifier,
    extractable: boolean,
    keyUsages: Iterable<KeyUsage>,
  ): Promise<CryptoKey> {
    const params = paramsFor(unwrapAlgorithm, WRAPS, unwrappingKey, "unwrapKey");
    const type = chosen(unwrappedKeyAlgorithm, IMPORTED);
    const data = ciphered(params, unwrappingKey, partOf(wrappedKey), false);
    const read = format === "jwk" ? parsedJwk(data.toText()) : data.toBuffer();
    return importedKey(format, read, type, extractable, keyUsages);
  }
}
