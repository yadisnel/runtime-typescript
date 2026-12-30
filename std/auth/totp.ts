// `totp` (047): one-time passwords of authenticator apps (RFC 6238), with HMAC-SHA1 as they all have it.

import { Bytes, constantTimeEquals } from "../bytes/bytes.ts";
import { wholeOf, wrapped } from "../bytes/native.ts";
import { Reader } from "../bytes/reader.ts";
import { Writer } from "../bytes/writer.ts";
import { run } from "../crypto/call.ts";
import { CryptoError } from "../crypto/errors.ts";
import { HMAC_SHA1 } from "../crypto/native.ts";
import { toBase32 } from "./encoding.ts";

/** The digits of a code of a single use and how long it lasts. */
export interface TotpOptions {
  digits?: 6 | 8;
  /** The seconds that a code lasts: 30 by default. */
  period?: i32;
}

const DIGITS = 6;
const LONG_DIGITS = 8;
const PERIOD: i32 = 30;
/** The steps before and after the one of now whose code is good too, for a clock that is not right. */
const WINDOW: i32 = 1;
const LAST_WINDOW: i32 = 10;
const MILLISECONDS = 1000;

/** The code of `secret` for the step `step` (RFC 4226, section 5.3). */
function codeOf(secret: Bytes, step: number, digits: number): string {
  const counter = new Writer(8);
  counter.u64be(wrapped<i64, u64>(wholeOf(step)));
  const mac = run(HMAC_SHA1, [secret, counter.finish()]);
  const at = mac.at(mac.length - 1) & 15;
  const value = new Reader(mac.slice(at)).u32be() % 2 ** 31;
  return String(value % 10 ** digits).padStart(digits, "0");
}

function stepOf(period: number): number {
  return Math.floor(Date.now() / MILLISECONDS / period);
}

function check(isRight: boolean, message: string): void {
  if (!isRight) {
    throw new CryptoError(message, "ERR_CRYPTO_INPUT");
  }
}

function checkSecret(secret: Bytes): void {
  if (secret.length === 0) {
    throw new CryptoError("the secret is empty", "ERR_CRYPTO_KEY");
  }
}

/**
 * The code of now.
 * @example
 * ```ts
 * import { random } from "rt:crypto";
 * const secret = random.bytes(20);
 * const code = totp.generate(secret);
 * console.log(code.length); // 6
 * ```
 */
export function generate(secret: Bytes, options: TotpOptions = {}): string {
  const period = options.period ?? PERIOD;
  checkSecret(secret);
  check(period > 0, "a code lasts at least one second");
  return codeOf(secret, stepOf(period), options.digits ?? DIGITS);
}

/**
 * Whether `code`, of six or eight digits, is the one of now or of a step near it.
 * @example
 * ```ts
 * import { random } from "rt:crypto";
 * const secret = random.bytes(20);
 * console.log(totp.verify(secret, totp.generate(secret))); // true
 * ```
 */
export function verify(secret: Bytes, code: string, options: { window?: i32 } = {}): boolean {
  const window = options.window ?? WINDOW;
  checkSecret(secret);
  check(window >= 0 && window <= LAST_WINDOW, "the window has from 0 to 10 steps");
  if (!/^\d+$/.test(code) || (code.length !== DIGITS && code.length !== LONG_DIGITS)) {
    return false;
  }
  const given = Bytes.from(code);
  const now = stepOf(PERIOD);
  let isRight = false;
  // Every step is tried, so the time does not say which one it was.
  for (let step = Math.max(0, now - window); step <= now + window; step += 1) {
    const expected = Bytes.from(codeOf(secret, step, code.length));
    isRight = constantTimeEquals(expected, given) || isRight;
  }
  return isRight;
}

/**
 * What an authenticator app reads, usually from a QR code, to have the codes of `account`.
 * @example
 * ```ts
 * import { random } from "rt:crypto";
 * const uri = totp.uri(random.bytes(20), "ada@example.com", "Shop");
 * console.log(uri.startsWith("otpauth://totp/")); // true
 * ```
 */
export function uri(secret: Bytes, account: string, issuer: string): string {
  checkSecret(secret);
  const label = `${encodeURIComponent(issuer)}:${encodeURIComponent(account)}`;
  const query = `secret=${toBase32(secret)}&issuer=${encodeURIComponent(issuer)}`;
  return `otpauth://totp/${label}?${query}&algorithm=SHA1&digits=${DIGITS}&period=${PERIOD}`;
}
