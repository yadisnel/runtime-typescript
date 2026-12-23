// A constant literal that must fit an array that may change is no readonly tuple.
export const plain = [1, 2] as const satisfies unknown[];
export const wrong = [1, "a"] as const satisfies number[];
export const inside = { list: [1] } as const satisfies { list: number[] };
export const kept = [1, 2] as const satisfies readonly number[];
kept.push(3); // It is readonly.
plain.push(1);
export const other = { list: 1 } as const satisfies { list: number[] };
export const text = "a" as const satisfies number;
