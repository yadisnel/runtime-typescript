// `jwt` (047): JSON Web Tokens (RFC 7519) in their compact form.

import { Bytes } from "../bytes/bytes.ts";
import type { Duration } from "../time/duration.ts";
import { validate } from "../validate/mod.ts";
import { fromBase64Url } from "./encoding.ts";
import { JwtError } from "./jwt_errors.ts";
import {
  algorithmFor,
  algorithmNamed,
  isFor,
  isSignatureOf,
  type JwtAlgorithm,
  type JwtKey,
  kidOf,
  signatureOf,
} from "./jwt_keys.ts";

export type { JwtAlgorithm, JwtKey } from "./jwt_keys.ts";

/** The claims with a meaning of their own (RFC 7519, section 4.1). */
export interface JwtClaims {
  iss?: string;
  sub?: string;
  aud?: string | string[];
  exp?: number;
  nbf?: number;
  iat?: number;
  jti?: string;
}

/** Where the keys of an issuer come from. */
export interface JwksSource {
  readonly url: string;
  /** The keys that may be the one named `kid`. */
  find(kid: string | undefined): Promise<JwtKey[]>;
}

/** The claims and the algorithm of a token that `jwt.sign` makes. */
export interface SignOptions {
  algorithm?: JwtAlgorithm;
  expiresIn?: Duration;
  issuer?: string;
  audience?: string | string[];
  subject?: string;
  kid?: string;
}

/** What `jwt.verify` asks of a token besides its signature. */
export interface VerifyOptions {
  issuer?: string;
  audience?: string;
  clockTolerance?: Duration;
  algorithms?: string[];
}

/** The members of a JSON object. */
type Members = Map<string, unknown>;

/** A token taken apart, with nothing of it checked. */
interface Parts {
  readonly header: object;
  readonly payload: object;
  readonly input: string;
  readonly signature: Bytes;
}

const MILLISECONDS = 1000;

function now(): number {
  return Math.floor(Date.now() / MILLISECONDS);
}

function encoded(json: string): string {
  return Bytes.from(json).toBase64(true);
}

function malformed(message: string): JwtError {
  return new JwtError(message, "ERR_JWT_MALFORMED");
}

function badClaim(name: string): JwtError {
  return new JwtError(`the claim ${name} is not the one asked for`, "ERR_JWT_CLAIM");
}

/** The JSON object of a part of a token. */
function objectOf(part: string): object {
  const bytes = fromBase64Url(part);
  if (bytes === null) {
    throw malformed("a part of the token is not base64url");
  }
  let value: unknown;
  try {
    value = JSON.parse(bytes.toText(true));
  } catch {
    throw malformed("a part of the token is not JSON");
  }
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    throw malformed("a part of the token is not a JSON object");
  }
  return value;
}

function membersOf(object: object): Members {
  return new Map(Object.entries(object));
}

/** The JSON text of an object. */
function textOf(members: Members): string {
  const parts = [...members].map(
    ([name, value]) => `${JSON.stringify(name)}:${JSON.stringify(value)}`,
  );
  return `{${parts.join(",")}}`;
}

function partsOf(token: string): Parts {
  const parts = token.split(".");
  const [header, payload, signature] = parts;
  if (
    parts.length !== 3 || header === undefined || payload === undefined || signature === undefined
  ) {
    throw malformed("a token has three parts");
  }
  const bytes = fromBase64Url(signature);
  if (bytes === null) {
    throw malformed("the signature of the token is not base64url");
  }
  return {
    header: objectOf(header),
    payload: objectOf(payload),
    input: `${header}.${payload}`,
    signature: bytes,
  };
}

/**
 * Makes a signed token with some claims.
 * @example
 * ```ts
 * import { Duration } from "rt:time";
 * import { random } from "rt:crypto";
 * const key: JwtKey = random.bytes(32);
 * const token = await jwt.sign({ role: "admin" }, key, { expiresIn: Duration.hours(1) });
 * const claims = await jwt.verify<{ role: string }>(token, key);
 * console.log(claims.role); // admin
 * ```
 */
export async function sign<C extends object>(
  claims: C,
  key: JwtKey,
  options: SignOptions = {},
): Promise<string> {
  const algorithm = options.algorithm ?? algorithmFor(key);
  const kid = options.kid ?? kidOf(key);
  const header = kid === undefined
    ? { alg: algorithm, typ: "JWT" }
    : { alg: algorithm, kid, typ: "JWT" };
  // The claims as JSON says them, without what it leaves out.
  const written: unknown = JSON.parse(JSON.stringify(claims));
  if (typeof written !== "object" || written === null || Array.isArray(written)) {
    throw malformed("the claims are not a JSON object");
  }
  const payload = membersOf(written);
  const issuedAt = payload.get("iat") ?? now();
  payload.set("iat", issuedAt);
  if (options.expiresIn !== undefined) {
    if (typeof issuedAt !== "number") {
      throw badClaim("iat");
    }
    payload.set("exp", issuedAt + Math.floor(options.expiresIn.totalSeconds()));
  }
  if (options.issuer !== undefined) {
    payload.set("iss", options.issuer);
  }
  if (options.audience !== undefined) {
    payload.set("aud", options.audience);
  }
  if (options.subject !== undefined) {
    payload.set("sub", options.subject);
  }
  const input = `${encoded(JSON.stringify(header))}.${encoded(textOf(payload))}`;
  return `${input}.${signatureOf(algorithm, key, input).toBase64(true)}`;
}

/** The algorithm of a token, when it is one accepted. */
function acceptedAlgorithm(header: Members, accepted: string[] | undefined): JwtAlgorithm {
  const name = header.get("alg");
  const algorithm = typeof name === "string" ? algorithmNamed(name) : null;
  if (algorithm === null || accepted?.includes(algorithm) === false) {
    throw new JwtError("the algorithm of the token is not accepted", "ERR_JWT_ALGORITHM");
  }
  if (header.has("crit")) {
    throw new JwtError("the token asks for extensions that are not known", "ERR_JWT_ALGORITHM");
  }
  return algorithm;
}

function isSource(keys: JwtKey | JwtKey[] | JwksSource): keys is JwksSource {
  return typeof keys === "object" && "find" in keys && "url" in keys;
}

async function keysFor(keys: JwtKey | JwtKey[] | JwksSource, kid: string | undefined): Promise<
  JwtKey[]
> {
  if (isSource(keys)) {
    return keys.find(kid);
  }
  return Array.isArray(keys) ? keys : [keys];
}

/** Checks that one of the keys signed the token. */
function checkSignature(parts: Parts, algorithm: JwtAlgorithm, keys: JwtKey[], kid: unknown): void {
  const isNamed = (key: JwtKey) => kid === undefined || (kidOf(key) ?? kid) === kid;
  const usable = keys.filter((key) => isFor(key, algorithm));
  if (usable.length === 0) {
    throw new JwtError("no key is of the algorithm of the token", "ERR_JWT_ALGORITHM");
  }
  const isSigned = usable
    .filter(isNamed)
    .some((key) => isSignatureOf(algorithm, key, parts.input, parts.signature));
  if (!isSigned) {
    throw new JwtError("no key made the signature of the token", "ERR_JWT_SIGNATURE");
  }
}

/** A claim that is a time, in seconds. */
function timeOf(claims: Members, name: string): number | undefined {
  const value = claims.get(name);
  if (value !== undefined && typeof value !== "number") {
    throw badClaim(name);
  }
  return value;
}

/** Whether the audience of a token has `wanted`; any does when it is not asked for. */
function hasAudience(audience: unknown, wanted: string | undefined): boolean {
  const all: unknown[] = Array.isArray(audience)
    ? audience
    : audience === undefined
    ? []
    : [audience];
  return (
    (wanted === undefined || all.includes(wanted)) && all.every((one) => typeof one === "string")
  );
}

function checkClaims(claims: Members, options: VerifyOptions): void {
  const tolerance = options.clockTolerance?.totalSeconds() ?? 0;
  const time = now();
  const expires = timeOf(claims, "exp");
  if (expires !== undefined && time - tolerance >= expires) {
    throw new JwtError("the token has expired", "ERR_JWT_EXPIRED");
  }
  const starts = timeOf(claims, "nbf");
  if (starts !== undefined && time + tolerance < starts) {
    throw new JwtError("the token is not valid yet", "ERR_JWT_NOT_YET_VALID");
  }
  timeOf(claims, "iat");
  if (!hasAudience(claims.get("aud"), options.audience)) {
    throw badClaim("aud");
  }
  if (options.issuer !== undefined && claims.get("iss") !== options.issuer) {
    throw badClaim("iss");
  }
}

/**
 * The claims of a token. Throws when its signature, its dates or its audience are wrong.
 * @example
 * ```ts
 * import { random } from "rt:crypto";
 * const key: JwtKey = random.bytes(32);
 * const token = await jwt.sign({ role: "admin" }, key);
 * const claims = await jwt.verify<{ role: string }>(token, key);
 * console.log(claims.role); // admin
 * ```
 */
export async function verify<C>(
  token: string,
  keys: JwtKey | JwtKey[] | JwksSource,
  options: VerifyOptions = {},
): Promise<C & JwtClaims> {
  const parts = partsOf(token);
  const header = membersOf(parts.header);
  const algorithm = acceptedAlgorithm(header, options.algorithms);
  const kid = header.get("kid");
  const found = await keysFor(keys, typeof kid === "string" ? kid : undefined);
  checkSignature(parts, algorithm, found, kid);
  checkClaims(membersOf(parts.payload), options);
  return validate<C & JwtClaims>(parts.payload);
}

/**
 * The header and the claims of a token whose signature nobody checked.
 * @example
 * ```ts
 * import { random } from "rt:crypto";
 * const token = await jwt.sign({ role: "admin" }, random.bytes(32));
 * const { payload } = jwt.decode(token);
 * console.log("role" in payload); // true
 * ```
 */
export function decode(token: string): { header: object; payload: object } {
  const { header, payload } = partsOf(token);
  return { header, payload };
}
