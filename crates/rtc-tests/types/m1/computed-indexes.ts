// A computed key whose value is not known gives an object literal an index signature.
declare const word: string;
declare const position: number;
declare const mark: unique symbol;
declare const anyMark: symbol;

const counts = { [word]: 1 };
export const known: number | undefined = counts.apples;
export const missing: number = counts.apples; // It may not be there.
export const wrong: string | undefined = counts[word]; // It is a number.

const mixed = { [word]: 1, label: "x" };
export const either: string | number | undefined = mixed[word];
export const label: string = mixed.label;
export const only: number | undefined = mixed[word]; // The signature covers `label` too.

const byPlace = { [position]: "a", size: 1 };
export const first: string | undefined = byPlace[0];
export const size: number = byPlace.size;
export const none = byPlace.other; // Only a number reads the signature.

const spread = { ...{ a: 1 }, [word]: 2 };
export const lost = spread.b; // A literal that spreads another keeps no signature.

export const marked = { [mark]: 1, [anyMark]: 2 };
export const needs: { a: number } = { [word]: 1 }; // `a` may be missing.
export const may: { a?: number } = { [word]: 1 };
const { [word]: taken } = counts;
export const given: number | undefined = taken;

enum Fruit {
  Apple = "apple",
}
export const named = { [Fruit.Apple]: 1 }.apple;
export const methods = { [word]() { return 1; } };
