// `validate` of `rt:validate` (048), which the context of a request (033) uses too.
import { isValid, issuesOf, madeOf } from "./native.ts";
import { refine } from "./validation_custom.ts";
import { errorOf, type ValidationError } from "./validation_errors.ts";

/** The error of a value that is no `T`. */
export function failure<T>(value: unknown): ValidationError {
  const parts: string[] = [];
  issuesOf<T>(value, parts, refine);
  return errorOf(parts);
}

/**
 * The value with its type. Throws a `ValidationError` that says everything that is wrong.
 * @example
 * ```ts
 * interface User { name: string; age: number }
 * const user = validate<User>({ name: "Ada", age: 36 });
 * console.log(user.name); // Ada
 * ```
 */
export function validate<T>(value: unknown): T {
  if (isValid<T>(value, refine)) {
    return madeOf<T>(value, refine);
  }
  throw failure<T>(value);
}
