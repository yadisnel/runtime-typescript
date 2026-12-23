// What `...` takes in an object literal.
declare const absent: undefined;
declare const text: string;
declare const more: boolean;
declare const either: string | { a: number };
declare const maybe: { a: number } | undefined;
declare const zero: 0 | { a: number };
declare const impossible: never;

export const nothing = { ...undefined };
export const empty = { ...null };
export const missing = { ...absent };
export const letters = { ...text };
export const some = { ...either };
export const never = { ...impossible };
export const flag = { ...more };
export const optional = { ...maybe };
export const falsy = { ...zero };
export const chosen = { ...(more && { a: 1 }) };
