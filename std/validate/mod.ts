// `rt:validate` (048): checks a value that the program knows nothing of against a type.

import { err, ok, type Result } from "rt:result";

import { isValid, madeOf } from "../web/native.ts";
import { failure, validate } from "../web/validated.ts";
import { refine } from "../web/validation_custom.ts";
import type { ValidationError } from "../web/validation_errors.ts";
import { schemaText } from "./native.ts";

export { validate } from "../web/validated.ts";
export { custom, type Refinement } from "../web/validation_custom.ts";
export { ValidationError, type ValidationIssue } from "../web/validation_errors.ts";
export {
  followLocale,
  type IssueCode,
  messages,
  type ValidationParams,
} from "../web/validation_messages.ts";
export type {
  Custom,
  Email,
  Integer,
  Iso8601,
  Max,
  MaxLength,
  Min,
  MinLength,
  Pattern,
  Trim,
  Url,
  Uuid,
} from "./refinements.ts";

/** The validator of a type. */
export interface Validator<T> {
  validate(value: unknown): T;
  tryValidate(value: unknown): Result<T, ValidationError>;
}

/**
 * The value with its type, or everything that is wrong, without throwing.
 * @example
 * ```ts
 * const read = tryValidate<{ age: number }>({ age: "x" });
 * console.log(read.isErr()); // true
 * ```
 */
export function tryValidate<T>(value: unknown): Result<T, ValidationError> {
  return isValid<T>(value, refine) ? ok(madeOf<T>(value, refine)) : err(failure<T>(value));
}

/**
 * Whether a value is of a type.
 * @example
 * ```ts
 * const value: unknown = { name: "Ada" };
 * if (is<{ name: string }>(value)) {
 *   console.log(value.name); // Ada
 * }
 * ```
 */
export function is<T>(value: unknown): value is T {
  return isValid<T>(value, refine);
}

/**
 * The checks of a type as an object that you can pass on.
 * @example
 * ```ts
 * const users = validator<{ name: string }>();
 * console.log(users.validate({ name: "Ada" }).name); // Ada
 * ```
 */
export function validator<T>(): Validator<T> {
  return { validate: (value) => validate<T>(value), tryValidate: (value) => tryValidate<T>(value) };
}

/**
 * The JSON Schema of a type.
 * @example
 * ```ts
 * const schema = JSON.stringify(jsonSchema<{ name: string }>());
 * console.log(schema.includes("name")); // true
 * ```
 */
export function jsonSchema<T>(): unknown {
  return JSON.parse(schemaText<T>());
}
