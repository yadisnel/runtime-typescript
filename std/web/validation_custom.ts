import { isValid, madeOf, type Refine } from "./native.ts";

/** A refinement of the program. */
export interface Refinement<T> {
  readonly name: string;
  check(v: T): string | null;
}

/** The refinements that the program declared, by name. */
const declared = new Map<string, (value: unknown) => string | null>();

/** Runs the refinement `name` on a value. */
export const refine: Refine = (name, value) => {
  const check = declared.get(name);
  if (check === undefined) {
    const error = new Error(
      `No refinement "${name}" is declared: call custom("${name}", check) first`,
    );
    error.code = "ERR_UNKNOWN_REFINEMENT";
    throw error;
  }
  return check(value);
};

/**
 * A rule of your own: `check` gives `null`, or what is wrong.
 * @example
 * ```ts
 * const even = custom<number>("even", (value) => (value % 2 === 0 ? null : "It has to be even."));
 * console.log(even.check(3)); // It has to be even.
 * ```
 */
export function custom<T>(name: string, check: (v: T) => string | null): Refinement<T> {
  declared.set(name, (value) =>
    isValid<T>(value, refine)
      ? check(madeOf<T>(value, refine))
      : `The refinement "${name}" is for another type`);
  return { name, check };
}
