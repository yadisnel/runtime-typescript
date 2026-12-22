// The methods of a union of arrays: where the arrays have no signature in common, those of an array of any element.
declare const either: string[] | number[];
declare const fixed: readonly string[] | boolean[];
const mapped: null = either.map((v) => [v]);
const kept: null = either.filter((v) => v !== "a");
const found: null = fixed.find((v) => v === true);
const total: null = either.reduce((all: string, v) => all + v, "");
const matched: null = ("".match(/ /) || []).map((s) => s.toLowerCase());
let pairs: [number, number][] = [[1, 2]];
pairs = pairs.concat([[3, 4], [5, 6]]);
pairs = pairs.concat([["a", 4]]);
fixed.push("a");
either.map((v) => v.length);
export { found, kept, mapped, matched, total };
