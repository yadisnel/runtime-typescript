// The exports of `rt:json` as its contracts declare them, for the programs of the suites until `std/json` exists.

import type { Bytes } from "rt:bytes";
import type { Result } from "rt:result";
import type { ValidationError } from "rt:validate";

export type JsonValue = null | boolean | f64 | string | JsonValue[] | JsonObject;

export declare class JsonObject { get(k: string): JsonValue | undefined; has(k: string): boolean; keys(): string[]; entries(): [string, JsonValue][]; size: i64; }

export declare class Codec<T> {
  parse(text: string | Bytes): T;
  tryParse(text: string | Bytes): Result<T, ValidationError | SyntaxError>;
  stringify(value: T): string;
}

export declare const json: {
  parse<T>(text: string | Bytes): T;
  tryParse<T>(text: string | Bytes): Result<T, ValidationError | SyntaxError>;
  stringify<T>(value: T, options?: { indent?: i32 | string; sortKeys?: boolean }): string;
  stringifyBytes<T>(value: T): Bytes;
  parseLines<T>(source: ReadableStream<Uint8Array> | AsyncIterable<string>): AsyncIterable<T>;
  stringifyLines<T>(items: AsyncIterable<T> | Iterable<T>): ReadableStream<Uint8Array>;
  codec<T>(options: CodecOptions<T>): Codec<T>;
  value(text: string | Bytes): JsonValue;
  pointer(v: JsonValue, path: string): JsonValue | undefined;
  equals(a: JsonValue, b: JsonValue): boolean;
  merge(target: JsonValue, patch: JsonValue): JsonValue;
};

// What the contracts name and do not declare.

export interface CodecOptions<T> { rename?: Partial<Record<keyof T & string, string>>; strict?: boolean }
