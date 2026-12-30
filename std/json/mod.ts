// `rt:json` (026): JSON with the code of each type made by the compiler, and trees for the texts of no known type.

import { Bytes } from "rt:bytes";
import { err, ok, type Result } from "rt:result";

import { ValidationError } from "../web/validation_errors.ts";
import { Codec, type CodecOptions } from "./codec.ts";
import { parsed, textOf } from "./decode.ts";
import { type StringifyOptions, written } from "./encode.ts";
import { linesOf, valuesOf } from "./lines.ts";
import { areEqual, type JsonValue, merged, pointed, valueOf } from "./value.ts";

export { Codec, type CodecOptions } from "./codec.ts";
export { JsonObject, type JsonValue } from "./value.ts";

/**
 * The JSON of typed values: what is read is checked against the type that you give.
 * @example
 * ```ts
 * interface User { id: number; name: string }
 * const user = json.parse<User>('{"id":1,"name":"Ada"}');
 * console.log(user.name); // Ada
 * console.log(json.tryParse<User>('{"id":"x"}').ok); // false
 * ```
 */
export const json = class {
  static parse<T>(text: string | Bytes): T {
    return parsed<T>(textOf(text), undefined);
  }

  static tryParse<T>(text: string | Bytes): Result<T, ValidationError | SyntaxError> {
    try {
      return ok(parsed<T>(textOf(text), undefined));
    } catch (error) {
      if (error instanceof ValidationError || error instanceof SyntaxError) {
        return err(error);
      }
      throw error;
    }
  }

  static stringify<T>(value: T, options: StringifyOptions = {}): string {
    return written(value, options);
  }

  static stringifyBytes<T>(value: T): Bytes {
    return Bytes.from(JSON.stringify(value));
  }

  static parseLines<T>(source: ReadableStream<Uint8Array> | AsyncIterable<string>): AsyncIterable<
    T
  > {
    return valuesOf<T>(source);
  }

  static stringifyLines<T>(items: AsyncIterable<T> | Iterable<T>): ReadableStream<Uint8Array> {
    return ReadableStream.from(linesOf(items));
  }

  static codec<T>(options: CodecOptions<T>): Codec<T> {
    return new Codec<T>(options);
  }

  static value(text: string | Bytes): JsonValue {
    return valueOf(textOf(text));
  }

  static pointer(v: JsonValue, path: string): JsonValue | undefined {
    return pointed(v, path);
  }

  static equals(a: JsonValue, b: JsonValue): boolean {
    return areEqual(a, b);
  }

  static merge(target: JsonValue, patch: JsonValue): JsonValue {
    return merged(target, patch);
  }
};
