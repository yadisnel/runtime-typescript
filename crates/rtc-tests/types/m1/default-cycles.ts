// A default that needs the type of its own name.
export function itself(a = a) {}
export function pair(a = b, b = a) {}
export function pattern([first = first]) {}
export function chain(a = b + 1, b = 2) {} // `b` has a type.
export function later(a = () => a) {} // The function runs later.
export function typed(a: number = a) {} // It has a type of its own.
export function asserted(a = a as number) {}
export const given: (a?: number) => void = (a = a) => {}; // A context gives it none before.
export const [one, two = one, three = three] = [1];
export const [left = right, right = 1] = [];
export const { [key]: key } = { a: 1 };
for (const { [label]: label } of [{ a: 1 }]) {
  label;
}
