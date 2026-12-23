// The last value of an iterator of the library is `undefined`, not `any`.
const numbers = [7].values().next();
export const wrong: number = numbers.value;
if (numbers.done !== true) { const right: number = numbers.value; right.toFixed(); }
new Map([["a", 1]]).entries().next().value.length;
new Set([1]).values().next().value.toFixed();
"ab"[Symbol.iterator]().next().value.length;
new Uint8Array(1).values().next().value.toFixed();
