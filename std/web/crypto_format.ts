// The formats of the keys of `crypto.subtle` (021 FR-009): bytes, `spki`, `pkcs8` and JSON Web Key.
import { ArrayBuffer } from "../lang/array_buffer.ts";
import { Uint8Array } from "../lang/typed_arrays.ts";
import {
  type BufferSource,
  EXPORT,
  EXPORT_FIELDS,
  fieldsOf,
  IMPORT,
  IMPORT_FIELDS,
  type Part,
  partOf,
  run,
} from "./crypto_call.ts";
import {
  type AlgorithmParams,
  CryptoKey,
  dataError,
  hashOf,
  invalidAccess,
  type KeyAlgorithm,
  type KeyType,
  type KeyUsage,
  notSupported,
  required,
  syntaxError,
  usagesOf,
} from "./crypto_key.ts";

/** The formats in which a key is read and written. */
export type KeyFormat = "jwk" | "pkcs8" | "raw" | "spki";

/** A key in JSON (RFC 7517). */
export interface JsonWebKey {
  alg?: string;
  crv?: string;
  d?: string;
  dp?: string;
  dq?: string;
  e?: string;
  ext?: boolean;
  k?: string;
  key_ops?: string[];
  kty?: string;
  n?: string;
  oth?: RsaOtherPrimesInfo[];
  p?: string;
  q?: string;
  qi?: string;
  use?: string;
  x?: string;
  y?: string;
}

/** Another prime of an RSA key that has more than two. */
export interface RsaOtherPrimesInfo {
  d?: string;
  r?: string;
  t?: string;
}

// The numbers of the formats and of the kinds of key in the runtime.
const FORMATS = ["raw", "spki", "pkcs8"];
export const RSA = 0;
const P256 = 1;
const P384 = 2;
const ED25519 = 3;
const X25519 = 4;

const DERIVES: readonly KeyUsage[] = ["deriveKey", "deriveBits"];
const NONE: readonly KeyUsage[] = [];

/** The usages that a key of the algorithm `name` may have. */
export function usagesFor(name: string, type: KeyType): readonly KeyUsage[] {
  const isPublic = type === "public";
  switch (name) {
    case "HMAC":
      return ["sign", "verify"];
    case "AES-KW":
      return ["wrapKey", "unwrapKey"];
    case "AES-CBC":
    case "AES-CTR":
    case "AES-GCM":
      return ["encrypt", "decrypt", "wrapKey", "unwrapKey"];
    case "HKDF":
    case "PBKDF2":
      return DERIVES;
    case "ECDH":
    case "X25519":
      return isPublic ? NONE : DERIVES;
    case "RSA-OAEP":
      return isPublic ? ["encrypt", "wrapKey"] : ["decrypt", "unwrapKey"];
    default:
      return isPublic ? ["verify"] : ["sign"];
  }
}

/** The number of the kind of a key of `algorithm`, which is no secret one. */
export function kindOf({ name, namedCurve }: KeyAlgorithm | AlgorithmParams): number {
  switch (name) {
    case "Ed25519":
      return ED25519;
    case "X25519":
      return X25519;
    case "ECDSA":
    case "ECDH": {
      const curve = required(namedCurve, "namedCurve");
      if (curve !== "P-256" && curve !== "P-384") {
        throw notSupported(`There is no curve '${curve}'`);
      }
      return curve === "P-256" ? P256 : P384;
    }
    default:
      return RSA;
  }
}

export function isAes(name: string): boolean {
  return name.startsWith("AES-");
}

function isSecret(name: string): boolean {
  return isAes(name) || name === "HMAC" || name === "HKDF" || name === "PBKDF2";
}

function bitsOf(number: Part): number {
  return number.length === 0 ? 0 : number.length * 8 - Math.clz32(number.at(0)) + 24;
}

/** What a key of `params` that is not secret says of its algorithm. */
export function algorithmOf(params: AlgorithmParams, material: Part, type: KeyType): KeyAlgorithm {
  const { name } = params;
  const kind = kindOf(params);
  if (kind !== RSA) {
    return kind === P256 || kind === P384
      ? { name, namedCurve: required(params.namedCurve, "namedCurve") }
      : { name };
  }
  const [modulus, exponent] = fieldsOf(run(EXPORT_FIELDS, [material], [RSA, privacyOf(type)]));
  if (modulus === undefined || exponent === undefined) {
    throw dataError("The key has no numbers");
  }
  return {
    name,
    modulusLength: bitsOf(modulus),
    publicExponent: new Uint8Array(exponent.toBuffer()),
    hash: { name: hashOf(params) },
  };
}

function privacyOf(type: KeyType): number {
  return type === "private" ? 1 : 0;
}

/** The name of a hash in the `alg` of a JSON Web Key: `256`. */
function hashDigits(algorithm: KeyAlgorithm): string {
  return algorithm.hash?.name.slice("SHA-".length) ?? "";
}

/** The `alg` of a key; none when its algorithm has no name there. */
function jwkAlgorithm(algorithm: KeyAlgorithm): string | undefined {
  const digits = hashDigits(algorithm);
  switch (algorithm.name) {
    case "HMAC":
      return `HS${digits}`;
    case "RSASSA-PKCS1-v1_5":
      return `RS${digits}`;
    case "RSA-PSS":
      return `PS${digits}`;
    case "RSA-OAEP":
      return digits === "1" ? "RSA-OAEP" : `RSA-OAEP-${digits}`;
    case "ECDSA":
      return algorithm.namedCurve === "P-256" ? "ES256" : "ES384";
    case "Ed25519":
      return "Ed25519";
    case "ECDH":
    case "X25519":
      return undefined;
    default:
      return `A${algorithm.length ?? 0}${algorithm.name.slice("AES-".length)}`;
  }
}

/** The `use` that a JSON Web Key of the algorithm `name` has when it says one. */
function jwkUse(name: string): string {
  const signs = name === "HMAC" || usagesFor(name, "private").includes("sign");
  return signs ? "sig" : "enc";
}

/** Checks what `jwk` says of its use, of its algorithm and of whether it leaves the program. */
function checkJwk(
  jwk: JsonWebKey,
  algorithm: KeyAlgorithm,
  isExtractable: boolean,
  usages: readonly KeyUsage[],
): void {
  if (usages.length > 0 && jwk.use !== undefined && jwk.use !== jwkUse(algorithm.name)) {
    throw dataError("The 'use' of the key is another one");
  }
  const operations = jwk.key_ops;
  if (operations !== undefined) {
    if (new Set(operations).size !== operations.length) {
      throw dataError("The 'key_ops' of the key has one twice");
    }
    if (usages.some((usage) => !operations.includes(usage))) {
      throw dataError("The 'key_ops' of the key lacks a usage");
    }
  }
  if (jwk.ext === false && isExtractable) {
    throw dataError("The 'ext' of the key says that it is not extractable");
  }
  const named = jwkAlgorithm(algorithm);
  const isOther = jwk.alg !== undefined && named !== undefined && jwk.alg !== named;
  if (isOther && !(algorithm.name === "Ed25519" && jwk.alg === "EdDSA")) {
    throw dataError("The 'alg' of the key is another one");
  }
}

/** The bytes of a field of a JSON Web Key. */
function fieldOf(text: string | undefined): Part {
  if (text === undefined || text.includes("=")) {
    throw dataError("The key lacks a field, or one of them is malformed");
  }
  try {
    return partOf(Uint8Array.fromBase64(text, { alphabet: "base64url" }));
  } catch (error) {
    throw dataError(error instanceof Error ? error.message : "A field of the key is malformed");
  }
}

function checkFamily(jwk: JsonWebKey, family: string): void {
  if (jwk.kty !== family) {
    throw dataError(`The 'kty' of the key is not '${family}'`);
  }
}

/** The numbers of `jwk`, in the order of `rt-std-crypto`. */
function numbersOf(jwk: JsonWebKey, kind: number, name: string, namedCurve?: string): Part[] {
  if (kind === RSA) {
    checkFamily(jwk, "RSA");
    if (jwk.oth !== undefined) {
      throw notSupported("A key of RSA has two primes");
    }
    const { n, e, d, p, q, dp, dq, qi } = jwk;
    return (d === undefined ? [n, e] : [n, e, d, p, q, dp, dq, qi]).map(fieldOf);
  }
  return curveNumbers(jwk, kind, name, namedCurve);
}

function curveNumbers(jwk: JsonWebKey, kind: number, name: string, namedCurve?: string): Part[] {
  const isCurve = kind === P256 || kind === P384;
  checkFamily(jwk, isCurve ? "EC" : "OKP");
  if (jwk.crv !== (isCurve ? namedCurve : name)) {
    throw dataError("The 'crv' of the key is another one");
  }
  const { x, y, d } = jwk;
  return [x, ...(isCurve ? [y] : []), ...(d === undefined ? [] : [d])].map(fieldOf);
}

/** What a secret key of `params` with `bits` bits says of its algorithm. */
export function secretAlgorithm(params: AlgorithmParams, bits: number): KeyAlgorithm {
  const { name } = params;
  if (name === "HMAC") {
    return { name, hash: { name: hashOf(params) }, length: bits };
  }
  return isAes(name) ? { name, length: bits } : { name };
}

/** How many bits of `material` the key has. */
function secretBits(params: AlgorithmParams, material: Part): number {
  const bits = material.length * 8;
  if (isAes(params.name) && bits !== 128 && bits !== 192 && bits !== 256) {
    throw dataError("A key of AES has 128, 192 or 256 bits");
  }
  if (params.name !== "HMAC") {
    return bits;
  }
  const length = params.length ?? bits;
  if (bits === 0 || length > bits || length <= bits - 8) {
    throw dataError("The key has another length");
  }
  return length;
}

function importSecret(
  format: KeyFormat,
  data: BufferSource | JsonWebKey,
  params: AlgorithmParams,
  isExtractable: boolean,
  given: Iterable<KeyUsage>,
): CryptoKey {
  const { name } = params;
  const isSeed = name === "HKDF" || name === "PBKDF2";
  if (format !== "raw" && (format !== "jwk" || isSeed)) {
    throw notSupported(`A key of ${name} has no format '${format}'`);
  }
  const usages = usagesOf(given, usagesFor(name, "secret"));
  if (isSeed && isExtractable) {
    throw syntaxError(`A key of ${name} is not extractable`);
  }
  const jwk = jwkOf(format, data);
  if (jwk !== undefined) {
    checkFamily(jwk, "oct");
  }
  // A copy: the program may write its bytes later.
  const material = jwk === undefined ? copied(data) : fieldOf(jwk.k);
  const algorithm = secretAlgorithm(params, secretBits(params, material));
  if (jwk !== undefined) {
    checkJwk(jwk, algorithm, isExtractable, usages);
  }
  return newKey("secret", isExtractable, algorithm, usages, material);
}

function isBytes(data: BufferSource | JsonWebKey): data is BufferSource {
  return data instanceof ArrayBuffer || ArrayBuffer.isView(data);
}

function wrongData(format: string): TypeError {
  const error = new TypeError(`The data of a key is not what the format '${format}' takes`);
  error.code = "ERR_INVALID_ARG_VALUE";
  return error;
}

function copied(data: BufferSource | JsonWebKey): Part {
  if (!isBytes(data)) {
    throw wrongData("raw");
  }
  return partOf(partOf(data).toBuffer());
}

/** The JSON Web Key of `data`; none in the other formats. */
function jwkOf(format: KeyFormat, data: BufferSource | JsonWebKey): JsonWebKey | undefined {
  if (format !== "jwk") {
    return undefined;
  }
  if (isBytes(data)) {
    throw wrongData(format);
  }
  return data;
}

function newKey(
  type: KeyType,
  isExtractable: boolean,
  algorithm: KeyAlgorithm,
  usages: KeyUsage[],
  material: Part,
): CryptoKey {
  if (type !== "public" && usages.length === 0) {
    throw syntaxError("The key has no usage");
  }
  return new CryptoKey(type, isExtractable, algorithm, usages, material);
}

/** The key of `data`, whose algorithm is that of `params`. */
export function importedKey(
  format: KeyFormat,
  data: BufferSource | JsonWebKey,
  params: AlgorithmParams,
  isExtractable: boolean,
  given: Iterable<KeyUsage>,
): CryptoKey {
  if (isSecret(params.name)) {
    return importSecret(format, data, params, isExtractable, given);
  }
  const kind = kindOf(params);
  const jwk = jwkOf(format, data);
  const isPrivate = jwk === undefined ? format === "pkcs8" : jwk.d !== undefined;
  const type = isPrivate ? "private" : "public";
  const usages = usagesOf(given, usagesFor(params.name, type));
  if (jwk !== undefined) {
    const numbers = numbersOf(jwk, kind, params.name, params.namedCurve);
    const read = run(IMPORT_FIELDS, numbers, [kind, privacyOf(type)]);
    const algorithm = algorithmOf(params, read, type);
    checkJwk(jwk, algorithm, isExtractable, usages);
    return newKey(type, isExtractable, algorithm, usages, read);
  }
  if (kind === RSA && format === "raw") {
    throw notSupported("A key of RSA has no format 'raw'");
  }
  if (!isBytes(data)) {
    throw wrongData(format);
  }
  const material = run(IMPORT, [partOf(data)], [FORMATS.indexOf(format), kind]);
  return newKey(type, isExtractable, algorithmOf(params, material, type), usages, material);
}

/** The key as a JSON Web Key. */
export function jwkFrom(key: CryptoKey): JsonWebKey {
  const { algorithm, type } = key;
  const shared: JsonWebKey = { key_ops: [...key.usages], ext: key.extractable };
  // The standard reads the `alg` of an elliptic curve and does not write it.
  const alg = algorithm.name === "ECDSA" ? undefined : jwkAlgorithm(algorithm);
  if (alg !== undefined) {
    shared.alg = alg;
  }
  if (type === "secret") {
    return { ...shared, kty: "oct", k: key.material$().toBase64Url() };
  }
  const kind = kindOf(algorithm);
  const numbers = fieldsOf(run(EXPORT_FIELDS, [key.material$()], [kind, privacyOf(type)]));
  const texts = numbers.map((number) => number.toBase64Url());
  if (kind === RSA) {
    return { ...shared, kty: "RSA", ...rsaFields(texts) };
  }
  const x = texts[0] ?? "";
  if (kind === P256 || kind === P384) {
    const crv = algorithm.namedCurve ?? "";
    const onCurve = { ...shared, kty: "EC", crv, x, y: texts[1] ?? "" };
    return type === "private" ? { ...onCurve, d: texts[2] ?? "" } : onCurve;
  }
  const point = { ...shared, kty: "OKP", crv: algorithm.name, x };
  return type === "private" ? { ...point, d: texts[1] ?? "" } : point;
}

function rsaFields(texts: readonly string[]): JsonWebKey {
  const [n = "", e = "", d, p = "", q = "", dp = "", dq = "", qi = ""] = texts;
  return d === undefined ? { n, e } : { n, e, d, p, q, dp, dq, qi };
}

/** The bytes of `key` in a format that is no JSON Web Key. */
export function exportedPart(format: KeyFormat, key: CryptoKey): Part {
  const { algorithm, type } = key;
  const place = FORMATS.indexOf(format);
  if (type === "secret") {
    if (format !== "raw") {
      throw notSupported(`A key of ${algorithm.name} has no format '${format}'`);
    }
    return key.material$();
  }
  const kind = kindOf(algorithm);
  if (place < 0 || (kind === RSA && format === "raw")) {
    throw notSupported(`A key of ${algorithm.name} has no format '${format}'`);
  }
  if (type !== (format === "pkcs8" ? "private" : "public")) {
    throw invalidAccess(`A ${type} key has no format '${format}'`);
  }
  return run(EXPORT, [key.material$()], [place, kind]);
}

/** Checks that the program may see `key`. */
export function checkExport(key: CryptoKey): void {
  const { name } = key.algorithm;
  if (name === "HKDF" || name === "PBKDF2") {
    throw notSupported(`A key of ${name} is not exported`);
  }
  if (!key.extractable) {
    throw invalidAccess("The key is not extractable");
  }
}
