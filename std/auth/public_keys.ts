// Public keys in PEM of their numbers, as a set of keys (RFC 7517) and a passkey (RFC 9053) have them.

import { pemOf } from "./pem.ts";

/** The start of the public key of each curve in DER, up to its coordinates (RFC 5480 and RFC 8410). */
const P256_START = "3059301306072a8648ce3d020106082a8648ce3d03010703420004";
const P384_START = "3076301006072a8648ce3d020106052b8104002203620004";
const ED25519_START = "302a300506032b6570032100";
/** `rsaEncryption` with its empty parameters. */
const RSA_ALGORITHM = "300d06092a864886f70d0101010500";

function hexByte(value: number): string {
  return value.toString(16).padStart(2, "0");
}

/** A value in DER: its tag, its length and its contents. */
function der(tag: string, contents: string): string {
  const length = contents.length / 2;
  if (length < 0x80) {
    return tag + hexByte(length) + contents;
  }
  const digits = length.toString(16);
  const written = digits.length % 2 === 0 ? digits : `0${digits}`;
  return tag + hexByte(0x80 + written.length / 2) + written + contents;
}

/** A number that is not negative in DER. */
function derNumber(hex: string): string {
  const digits = hex.replace(/^(?:00)+(?=..)/, "");
  return der("02", /^[89a-f]/.test(digits) ? `00${digits}` : digits);
}

/** The key of a curve, whose coordinates have `digits` digits; null when they do not. */
function curveKey(start: string, digits: number, coordinates: readonly string[]): string | null {
  return coordinates.every((one) => one.length === digits)
    ? pemOf(start + coordinates.join(""))
    : null;
}

/** The key of P-256 of its coordinates in hexadecimal; null for coordinates of another length. */
export function p256Key(x: string, y: string): string | null {
  return curveKey(P256_START, 64, [x, y]);
}

export function p384Key(x: string, y: string): string | null {
  return curveKey(P384_START, 96, [x, y]);
}

export function ed25519Key(x: string): string | null {
  return curveKey(ED25519_START, 64, [x]);
}

/** The RSA key of its modulus and its exponent; null without one of them. */
export function rsaKey(modulus: string, exponent: string): string | null {
  if (modulus === "" || exponent === "") {
    return null;
  }
  const numbers = der("30", derNumber(modulus) + derNumber(exponent));
  return pemOf(der("30", RSA_ALGORITHM + der("03", `00${numbers}`)));
}
