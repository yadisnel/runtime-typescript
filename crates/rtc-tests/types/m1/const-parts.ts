// A `const` type parameter that takes a part of an argument keeps the literals of that part, and of no other.

interface Field {
  readonly type: "text" | readonly string[];
  readonly required?: boolean;
}

declare function define<const O extends { readonly [K in keyof O]: Field }, T>(given: {
  options: O;
  beside: T;
  run: (options: O) => void;
}): { options: O; beside: T };

declare function deep<const O>(given: { at: { of: O }; other: { of: string[] } }): O;

export const made = define({
  options: { mode: { type: ["dev", "prod"], required: true }, name: { type: "text" } },
  beside: ["dev", "prod"],
  run: (options) => {
    const first: "dev" = options.mode.type[0];
    const wrong: "prod" = options.mode.type[0];
    options.name.type;
  },
});

export const required: true = made.options.mode.required;
export const modes: readonly ["dev", "prod"] = made.options.mode.type;
export const swapped: readonly ["prod", "dev"] = made.options.mode.type;
export const beside: readonly ["dev", "prod"] = made.beside;
export const inner: readonly [1, { readonly a: "b" }] = deep({ at: { of: [1, { a: "b" }] }, other: { of: ["c"] } });
export const other: readonly [2] = deep({ at: { of: [1] }, other: { of: [] } });
