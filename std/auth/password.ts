// `password`: passwords as they are stored, new ones with Argon2id and those of other systems with bcrypt or scrypt.

import { Bytes, constantTimeEquals } from "../bytes/bytes.ts";
import { runApart } from "../crypto/call.ts";
import { CryptoError } from "../crypto/errors.ts";
import { argon2id } from "../crypto/kdf.ts";
import { BCRYPT, SCRYPT } from "../crypto/native.ts";
import { bytes as randomBytes } from "../crypto/random.ts";
import { i32, i64 } from "../num/mod.ts";

const MEMORY_KIB: i32 = 65536;
const ITERATIONS: i32 = 3;
const PARALLELISM: i32 = 4;
const SALT_LENGTH: i32 = 16;
/** The start of a hash of now, up to its salt. */
const CURRENT = `$argon2id$v=19$m=${MEMORY_KIB},t=${ITERATIONS},p=${PARALLELISM}$`;
/** The rest of it: the 16 bytes of the salt and the 32 of the key. */
const CURRENT_REST = /^[A-Za-z0-9+/]{22}\$[A-Za-z0-9+/]{43}$/;

const ARGON2ID = /^\$argon2id\$v=19\$m=(\d{1,9}),t=(\d{1,9}),p=(\d{1,9})\$([^$]+)\$([^$]+)$/;
const SCRYPT_TEXT = /^\$scrypt\$ln=(\d{1,2}),r=(\d{1,9}),p=(\d{1,9})\$([^$]+)\$([^$]+)$/;
/** The variants of bcrypt whose hash is the same; `$2x$` is of an implementation with a defect. */
const BCRYPT_TEXT = /^\$2[aby]\$(\d\d)\$([./A-Za-z0-9]{22})([./A-Za-z0-9]{31})$/;

const BCRYPT_LETTERS = "./ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
const BASE64_LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

function unknownText(): CryptoError {
  return new CryptoError("the text is not a password hash", "ERR_CRYPTO_INPUT");
}

/** `bytes` in base64 without padding, as the PHC format has it. */
function toPhc(bytes: Bytes): string {
  return bytes.toBase64().replaceAll("=", "");
}

function fromPhc(text: string): Bytes {
  if (!/^[A-Za-z0-9+/]+$/.test(text) || text.length % 4 === 1) {
    throw unknownText();
  }
  return Bytes.view(Uint8Array.fromBase64(text));
}

/** The bytes of a text in the base64 of bcrypt, which has other letters. */
function fromBcrypt(text: string): Bytes {
  let standard = "";
  for (const letter of text) {
    standard += BASE64_LETTERS.charAt(BCRYPT_LETTERS.indexOf(letter));
  }
  return Bytes.view(Uint8Array.fromBase64(standard));
}

/**
 * What to keep in the database in place of a password.
 * @example
 * ```ts
 * const stored = await password.hash("correct horse");
 * console.log(await password.verify("correct horse", stored)); // true
 * ```
 */
export async function hash(password: string): Promise<string> {
  const salt = randomBytes(SALT_LENGTH);
  const key = await argon2id(password, salt, {
    memoryKiB: MEMORY_KIB,
    iterations: ITERATIONS,
    parallelism: PARALLELISM,
  });
  return `${CURRENT}${toPhc(salt)}$${toPhc(key)}`;
}

/** A hash taken apart: the operation that makes it again, and what it gave. */
interface Stored {
  readonly expected: Bytes;
  again(password: string): Promise<Bytes>;
}

function argon2Of(phc: string): Stored | null {
  const [, memory, iterations, parallelism, salt = "", key = ""] = ARGON2ID.exec(phc) ?? [];
  if (memory === undefined || iterations === undefined || parallelism === undefined) {
    return null;
  }
  const expected = fromPhc(key);
  const options = {
    memoryKiB: i32.parse(memory),
    iterations: i32.parse(iterations),
    parallelism: i32.parse(parallelism),
    length: i32.parse(`${expected.length}`),
  };
  const salted = fromPhc(salt);
  return { expected, again: (password) => argon2id(password, salted, options) };
}

function scryptOf(phc: string): Stored | null {
  const [, cost, size, lanes, salt = "", key = ""] = SCRYPT_TEXT.exec(phc) ?? [];
  if (cost === undefined || size === undefined || lanes === undefined) {
    return null;
  }
  const expected = fromPhc(key);
  const numbers = [i64.parse(cost), i64.parse(size), i64.parse(lanes), expected.length];
  const salted = fromPhc(salt);
  return { expected, again: (password) => runApart(SCRYPT, [password, salted], numbers) };
}

function bcryptOf(phc: string): Stored | null {
  const [, cost, salt = "", key = ""] = BCRYPT_TEXT.exec(phc) ?? [];
  if (cost === undefined) {
    return null;
  }
  const numbers = [i64.parse(cost)];
  const salted = fromBcrypt(salt);
  return {
    expected: fromBcrypt(key),
    again: (password) => runApart(BCRYPT, [password, salted], numbers),
  };
}

/**
 * Whether a password is the one that `hash` was given.
 * @example
 * ```ts
 * const stored = await password.hash("correct horse");
 * console.log(await password.verify("wrong", stored)); // false
 * ```
 */
export async function verify(password: string, phc: string): Promise<boolean> {
  const stored = argon2Of(phc) ?? bcryptOf(phc) ?? scryptOf(phc);
  if (stored === null) {
    throw unknownText();
  }
  return constantTimeEquals(await stored.again(password), stored.expected);
}

/**
 * Whether a kept hash was made with other costs than those of now: hash the password again when it signs in.
 * @example
 * ```ts
 * const stored = await password.hash("correct horse");
 * console.log(password.needsRehash(stored)); // false
 * ```
 */
export function needsRehash(phc: string): boolean {
  return !phc.startsWith(CURRENT) || !CURRENT_REST.test(phc.slice(CURRENT.length));
}
