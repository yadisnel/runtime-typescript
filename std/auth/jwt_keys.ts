// The keys of `jwt` (047): what each one is, and the signature of each algorithm with it.

import { Bytes } from "../bytes/bytes.ts";
import * as ecdsa from "../crypto/ecdsa.ts";
import * as ed25519 from "../crypto/ed25519.ts";
import { CryptoError } from "../crypto/errors.ts";
import * as hmac from "../crypto/hmac.ts";
import { parsePem } from "../crypto/keys.ts";
import * as rsa from "../crypto/rsa.ts";
import { derOfRaw, rawOfDer } from "./ecdsa_form.ts";
import { JwtError } from "./jwt_errors.ts";
import { type Secret, secretBytes } from "./signed.ts";

/** The algorithms that sign a token. */
export type JwtAlgorithm =
  | "HS256"
  | "HS384"
  | "HS512"
  | "RS256"
  | "PS256"
  | "ES256"
  | "ES384"
  | "EdDSA";

export interface PemKey {
  readonly pem: string;
  readonly kid?: string;
}

/** A secret of HMAC, or a key in PEM. */
export type JwtKey = Secret | PemKey;

type Kind = "secret" | "rsa" | "p256" | "p384" | "ed25519";

const ALGORITHMS: readonly JwtAlgorithm[] = [
  "HS256",
  "HS384",
  "HS512",
  "RS256",
  "PS256",
  "ES256",
  "ES384",
  "EdDSA",
];

/** The bytes of each of the two numbers of a signature. */
const P256_SIZE: i64 = 32;
const P384_SIZE: i64 = 48;

const PEM_START = "-----BEGIN ";
/** The identifiers of the algorithms in the DER of a key. */
const OF_RSA = "06092a864886f70d010101";
const OF_P256 = "06082a8648ce3d030107";
const OF_P384 = "06052b81040022";
const OF_ED25519 = "06032b6570";
/** What comes before the 32 bytes of an Ed25519 key (RFC 8410). */
const ED25519_PUBLIC = "032100";
const ED25519_SECRET = "04220420";
const ED25519_DIGITS = 64;

function unusable(message: string): CryptoError {
  return new CryptoError(message, "ERR_CRYPTO_KEY");
}

/** The algorithm named `name`; null when there is none. */
export function algorithmNamed(name: string): JwtAlgorithm | null {
  return ALGORITHMS.find((algorithm) => algorithm === name) ?? null;
}

/** The bytes of a secret. A key in PEM taken for one would let whoever has the public key sign. */
function secretOf(key: Secret): Bytes {
  const bytes = secretBytes(key);
  if (bytes.toText().includes(PEM_START)) {
    throw unusable("a key in PEM goes in { pem }, not as a secret");
  }
  return bytes;
}

function kindOfDer(type: string, hex: string): Kind {
  if (type.startsWith("RSA ") || hex.includes(OF_RSA)) {
    return "rsa";
  }
  if (hex.includes(OF_P256)) {
    return "p256";
  }
  if (hex.includes(OF_P384)) {
    return "p384";
  }
  if (hex.includes(OF_ED25519)) {
    return "ed25519";
  }
  throw unusable("the key is not one of RSA, P-256, P-384 or Ed25519");
}

/** The key of a PEM text: the last block, since a file of a curve may start with its parameters. */
function blockOf(pem: string): { type: string; hex: string } {
  const block = parsePem(pem).at(-1);
  if (block === undefined) {
    throw unusable("the text has no key in PEM");
  }
  return { type: block.type, hex: block.der.toHex() };
}

/** The 32 bytes of an Ed25519 key after `mark`. */
function ed25519Key(pem: string, mark: string): Bytes {
  const { hex } = blockOf(pem);
  const at = hex.indexOf(mark, hex.indexOf(OF_ED25519)) + mark.length;
  const digits = hex.slice(at, at + ED25519_DIGITS);
  if (at < mark.length || digits.length !== ED25519_DIGITS) {
    throw unusable("the key is not the one of Ed25519 that the operation takes");
  }
  return Bytes.view(Uint8Array.fromHex(digits));
}

function isPem(key: JwtKey): key is PemKey {
  return typeof key !== "string" && !(key instanceof Bytes);
}

function kindOf(key: JwtKey): Kind {
  if (!isPem(key)) {
    return "secret";
  }
  const { type, hex } = blockOf(key.pem);
  return kindOfDer(type, hex);
}

/** The kind of key of each algorithm. */
function kindFor(algorithm: JwtAlgorithm): Kind {
  switch (algorithm) {
    case "HS256":
    case "HS384":
    case "HS512":
      return "secret";
    case "RS256":
    case "PS256":
      return "rsa";
    case "ES256":
      return "p256";
    case "ES384":
      return "p384";
    case "EdDSA":
      return "ed25519";
  }
}

export function kidOf(key: JwtKey): string | undefined {
  return isPem(key) ? key.kid : undefined;
}

/** The algorithm of `key` when nobody asks for one. */
export function algorithmFor(key: JwtKey): JwtAlgorithm {
  switch (kindOf(key)) {
    case "secret":
      return "HS256";
    case "rsa":
      return "RS256";
    case "p256":
      return "ES256";
    case "p384":
      return "ES384";
    case "ed25519":
      return "EdDSA";
  }
}

/** Whether `key` is of the kind that `algorithm` takes. */
export function isFor(key: JwtKey, algorithm: JwtAlgorithm): boolean {
  return kindOf(key) === kindFor(algorithm);
}

function hmacOf(algorithm: JwtAlgorithm): hmac.HmacAlgorithm {
  switch (algorithm) {
    case "HS384":
      return "sha384";
    case "HS512":
      return "sha512";
    default:
      return "sha256";
  }
}

function otherKey(algorithm: JwtAlgorithm): JwtError {
  return new JwtError(`the key is not one of ${algorithm}`, "ERR_JWT_ALGORITHM");
}

/** The signature of `input` with `algorithm`. */
export function signatureOf(algorithm: JwtAlgorithm, key: JwtKey, input: string): Bytes {
  if (!isFor(key, algorithm)) {
    throw otherKey(algorithm);
  }
  if (!isPem(key)) {
    return hmac.sign(hmacOf(algorithm), secretOf(key), input);
  }
  switch (algorithm) {
    case "ES256":
      return rawOfDer(ecdsa.sign("p256", key.pem, input), P256_SIZE);
    case "ES384":
      return rawOfDer(ecdsa.sign("p384", key.pem, input), P384_SIZE);
    case "EdDSA":
      return ed25519.sign(ed25519Key(key.pem, ED25519_SECRET), input);
    case "PS256":
      return rsa.sign("pss-sha256", key.pem, input);
    default:
      return rsa.sign("pkcs1-sha256", key.pem, input);
  }
}

/** Whether `key`, of the kind of `algorithm`, made `signature` for `input`. */
export function isSignatureOf(
  algorithm: JwtAlgorithm,
  key: JwtKey,
  input: string,
  signature: Bytes,
): boolean {
  if (!isPem(key)) {
    return hmac.verify(hmacOf(algorithm), secretOf(key), input, signature);
  }
  switch (algorithm) {
    case "ES256":
      return isEcdsa("p256", P256_SIZE, key.pem, input, signature);
    case "ES384":
      return isEcdsa("p384", P384_SIZE, key.pem, input, signature);
    case "EdDSA":
      return ed25519.verify(ed25519Key(key.pem, ED25519_PUBLIC), input, signature);
    case "PS256":
      return rsa.verify("pss-sha256", key.pem, input, signature);
    default:
      return rsa.verify("pkcs1-sha256", key.pem, input, signature);
  }
}

function isEcdsa(
  curve: ecdsa.Curve,
  size: i64,
  pem: string,
  input: string,
  signature: Bytes,
): boolean {
  return signature.length === size * 2 && ecdsa.verify(curve, pem, input, derOfRaw(signature));
}
