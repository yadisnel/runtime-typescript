// What `rt:validate` asks of the compiler (048): it makes the code of each function for each type. No program imports this
// file.

/** Runs the refinement `name` of the program: `null` for a value that it accepts, and a message for another. */
export type Refine = (name: string, value: unknown) => string | null;

/** Whether a value is a `T`. It stops at the first problem. */
export declare function isValid<T>(value: unknown, refine: Refine): boolean;
/** Adds to `parts` five texts for each problem: path, code, what was expected, the kind of the value and a message. */
export declare function issuesOf<T>(value: unknown, parts: string[], refine: Refine): void;
/** The `T` that a value is, once `isValid` said yes. */
export declare function madeOf<T>(value: unknown, refine: Refine): T;
/** The JSON Schema of `T`. */
export declare function schemaText<T>(): string;
