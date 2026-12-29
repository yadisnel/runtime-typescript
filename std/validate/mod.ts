// `rt:validate` (048): checks a value that the program knows nothing of against a type.

import { err, ok, type Result } from "rt:result";

import { refine } from "../web/validation_custom.ts";
import { errorOf, type ValidationError } from "../web/validation_errors.ts";
import { issuesOf, isValid, madeOf, schemaText } from "./native.ts";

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

/** The error of a value that is no `T`. */
function failure<T>(value: unknown): ValidationError {
  const parts: string[] = [];
  issuesOf<T>(value, parts, refine);
  return errorOf(parts);
}

export function validate<T>(value: unknown): T {
  if (isValid<T>(value, refine)) {
    return madeOf<T>(value, refine);
  }
  throw failure<T>(value);
}

export function tryValidate<T>(value: unknown): Result<T, ValidationError> {
  return isValid<T>(value, refine) ? ok(madeOf<T>(value, refine)) : err(failure<T>(value));
}

export function is<T>(value: unknown): value is T {
  return isValid<T>(value, refine);
}

export function validator<T>(): Validator<T> {
  return { validate: (value) => validate<T>(value), tryValidate: (value) => tryValidate<T>(value) };
}

export function jsonSchema<T>(): unknown {
  return JSON.parse(schemaText<T>());
}
