// How the values that JSON does not have go through the network (`contracts/wire.md`). The compiler writes, in the
// module of the functions, what reads the input and writes the output of each one, with these parts.
import { parsed } from "../../json/decode.ts";
import { retyped } from "../../lang/native.ts";
import { f32 as toF32, i64 as toI64, u64 as toU64 } from "../../num/convert.ts";
import { decimal } from "../../num/decimal.ts";
import { HttpError } from "../../web/http_error.ts";
import { ValidationError } from "../../web/texts.ts";
import { validate } from "../../web/validated.ts";
import { custom } from "../../web/validation_custom.ts";
import { errorOf } from "../../web/validation_errors.ts";
import { invalid } from "./error.ts";
import type { Fields } from "./input.ts";

const BAD_REQUEST = 400;
const DIGITS = /^-?(?:0|[1-9][0-9]*)$/;
/** The most characters of an integer of 64 bits. */
const LONGEST = 20;
const LEAST_I64 = -0x8000_0000_0000_0000n;
const GREATEST_I64 = 0x7fff_ffff_ffff_ffffn;
const GREATEST_U64 = 0xffff_ffff_ffff_ffffn;

/** The numbers that JSON does not have. */
export type Special = "NaN" | "Infinity" | "-Infinity" | "-0";
type Named<Name extends string> = string & {
  readonly __custom?: { readonly [name in Name]: true };
};
export type LongText = Named<"rt:i64">;
export type UnsignedText = Named<"rt:u64">;
export type BigText = Named<"rt:bigint">;
export type DecimalText = Named<"rt:decimal">;
export type UrlText = Named<"rt:url">;
export type BytesText = Named<"rt:base64">;

function isWithin(text: string, least: bigint, greatest: bigint): boolean {
  if (text.length > LONGEST || !DIGITS.test(text)) {
    return false;
  }
  const value = BigInt(text);
  return value >= least && value <= greatest;
}

function succeeds(make: () => unknown): boolean {
  try {
    make();
    return true;
  } catch {
    return false;
  }
}

custom<string>("rt:i64", (text) =>
  isWithin(text, LEAST_I64, GREATEST_I64) ? null : "Expected the digits of an i64");
custom<string>("rt:u64", (text) =>
  isWithin(text, 0n, GREATEST_U64) ? null : "Expected the digits of a u64");
custom<string>("rt:bigint", (text) => DIGITS.test(text) ? null : "Expected the digits of a bigint");
custom<string>("rt:decimal", (text) =>
  succeeds(() => decimal.from(text)) ? null : "Expected the digits of a decimal");
custom<string>("rt:url", (text) => URL.canParse(text) ? null : "Expected a URL");
custom<string>("rt:base64", (text) =>
  succeeds(() => Uint8Array.fromBase64(text)) ? null : "Expected bytes in base64");

export function readNumber(value: number | Special): number {
  return typeof value === "number" ? value : Number(value);
}

export function writeNumber(value: number): number | Special {
  if (Number.isNaN(value)) {
    return "NaN";
  }
  if (!Number.isFinite(value)) {
    return value > 0 ? "Infinity" : "-Infinity";
  }
  return Object.is(value, -0) ? "-0" : value;
}

export function readSingle(value: f32 | Special): f32 {
  return typeof value === "number" ? value : toF32(Number(value));
}

export function writeSingle(value: f32): number | Special {
  return writeNumber(Number(value));
}

export function readLong(text: LongText): i64 {
  return toI64(BigInt(text));
}

export function readUnsigned(text: UnsignedText): u64 {
  return toU64(BigInt(text));
}

export function readBig(text: BigText): bigint {
  return BigInt(text);
}

export function writeLong(value: i64): string {
  return `${value}`;
}

export function writeUnsigned(value: u64): string {
  return `${value}`;
}

export function writeBig(value: bigint): string {
  return `${value}`;
}

export function readDecimal(text: DecimalText): decimal {
  return decimal.from(text);
}

export function writeDecimal(value: decimal): string {
  return value.toString();
}

export function readDate(value: number | null): Date {
  return new Date(value ?? NaN);
}

export function writeDate(value: Date): number | null {
  const time = value.getTime();
  return Number.isNaN(time) ? null : time;
}

export function readUrl(text: UrlText): URL {
  return new URL(text);
}

export function writeUrl(value: URL): string {
  return value.href;
}

export function readBytes(text: BytesText): Uint8Array<ArrayBuffer> {
  return Uint8Array.fromBase64(text);
}

export function writeBytes(value: Uint8Array): string {
  return value.toBase64();
}

/** The same value, of a type that has the members of an enum by their names, or by their values. */
export function same<T, U>(value: T): U {
  return retyped<T, U>(value);
}

/** `value` once it is known to be what the brands of `T` ask. */
export function held<T>(value: T): T {
  return validate<T>(value);
}

/** The same for an integer of 64 bits, which the validators take as a `bigint`. */
export function heldLong<T>(text: LongText | UnsignedText): T {
  return validate<T>(BigInt(text));
}

export function isList(value: unknown): value is readonly unknown[] {
  return Array.isArray(value);
}

/** The `W` of a request that has no input: `undefined`, or the error that says what it had to be. */
export function absent<W>(): W {
  return validate<W>(undefined);
}

/** The `W` that `text` has in JSON. */
export function wireOf<W>(text: string): W {
  return parsed<W>(text, undefined);
}

/** The JSON of `value`. */
export function textIn<W>(value: W): string {
  return JSON.stringify(value) ?? "null";
}

/** What the compiler writes for the input and the output of a function. */
interface Coder<I, O> {
  /** The input of a request that has none, which is an error unless `isOptional`. */
  nothing: () => I;
  isOptional: boolean;
  reads: (text: string) => I;
  /** What makes the input from the fields of a form, when they can say it. */
  fields?: (names: readonly string[], values: readonly string[]) => I;
  writes: (output: O) => string | undefined;
  /** What reads an output again. */
  returns?: (text: string) => O;
}

function checked<T>(make: () => T): T {
  try {
    return make();
  } catch (error) {
    if (error instanceof ValidationError) {
      throw invalid(error);
    }
    if (error instanceof SyntaxError) {
      throw new HttpError(BAD_REQUEST, "The input is not JSON", { cause: error });
    }
    throw error;
  }
}

/** The input and the output of a function as they go through the network. */
export class Wire<I, O> {
  /** The module of the functions gives it to each one that a `*.server.ts` file exports. */
  coder: Coder<I, O> | undefined = undefined;

  #known(): Coder<I, O> {
    const { coder } = this;
    if (coder === undefined) {
      const error = new TypeError("Only a function that a '*.server.ts' file exports has a URL");
      error.code = "ERR_FN_PRIVATE";
      throw error;
    }
    return coder;
  }

  /** The input that `text` has; an empty text has none. */
  input(text: string): I {
    const { nothing, reads } = this.#known();
    return checked(() => text === "" ? nothing() : reads(text));
  }

  /** The input that the fields of a form are. */
  inputOfFields({ names, values }: Fields): I {
    const { fields, isOptional, nothing } = this.#known();
    // The form of an action without an input has a button alone.
    if (names.length === 0 && isOptional) {
      return nothing();
    }
    if (fields === undefined) {
      throw invalid(errorOf(["", "type", "object", "string", ""]));
    }
    return checked(() => fields(names, values));
  }

  /** The text of an output; `undefined` when there is none. */
  output(output: O): string | undefined {
    return this.#known().writes(output);
  }

  /** The output that `text`, which `output` gave, has. */
  outputOf(text: string): O {
    const { returns } = this.#known();
    if (returns === undefined) {
      throw new TypeError("Only the action of a form reads its output again");
    }
    return returns(text);
  }
}
