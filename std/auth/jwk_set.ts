// The public keys of a set (RFC 7517).

import { is } from "../validate/mod.ts";
import { fromBase64Url } from "./encoding.ts";
import type { PemKey } from "./jwt_keys.ts";
import { ed25519Key, p256Key, p384Key, rsaKey } from "./public_keys.ts";

/** What a key of a set has, of all that it may have. */
interface Jwk {
  kty: string;
  kid?: string;
  use?: string;
  crv?: string;
  x?: string;
  y?: string;
  n?: string;
  e?: string;
}

/** The hexadecimal digits of the shortest RSA modulus that signs tokens: 2048 bits (RFC 7518, section 3.3). */
const LEAST_RSA_DIGITS = 512;

function hexOf(text: string | undefined): string {
  return fromBase64Url(text ?? "")?.toHex() ?? "";
}

/** The public key of `key` in PEM; null for one that `jwt` does not use. */
function pemOfJwk(key: Jwk): string | null {
  const [x, y] = [hexOf(key.x), hexOf(key.y)];
  if (key.kty === "RSA") {
    const modulus = hexOf(key.n).replace(/^(?:00)+/, "");
    return modulus.length < LEAST_RSA_DIGITS ? null : rsaKey(modulus, hexOf(key.e));
  }
  switch (`${key.kty} ${key.crv ?? ""}`) {
    case "EC P-256":
      return p256Key(x, y);
    case "EC P-384":
      return p384Key(x, y);
    case "OKP Ed25519":
      return ed25519Key(x);
    default:
      return null;
  }
}

/** The keys of a set that sign tokens; null for a text that is no set. */
export function keysOf(text: string): PemKey[] | null {
  let set: unknown;
  try {
    set = JSON.parse(text);
  } catch {
    return null;
  }
  if (!is<{ keys: unknown[] }>(set)) {
    return null;
  }
  const found: PemKey[] = [];
  for (const key of set.keys) {
    // A set may have keys of other uses and of algorithms to come: they are left out (RFC 7517, section 5).
    const pem = is<Jwk>(key) && key.use !== "enc" ? pemOfJwk(key) : null;
    if (pem !== null && is<Jwk>(key)) {
      found.push(key.kid === undefined ? { pem } : { pem, kid: key.kid });
    }
  }
  return found;
}
