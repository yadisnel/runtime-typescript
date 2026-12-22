// Where `Array.isArray` holds, a union keeps its arrays, read-only ones included.
declare const one: string | number | ReadonlyArray<string | number>;
export const joined: string = Array.isArray(one) ? one.slice().reverse().join() : String(one);
if (Array.isArray(one)) { const list: readonly (string | number)[] = one; console.log(list); const text: string = one; console.log(text); }
declare const two: string | number[];
if (Array.isArray(two)) { const list: number[] = two; console.log(list); } else { const text: string = two; const list: number[] = two; console.log(text, list); }
declare const some: unknown;
if (Array.isArray(some)) { const list: unknown[] = some; console.log(list); const text: string = some; console.log(text); }
