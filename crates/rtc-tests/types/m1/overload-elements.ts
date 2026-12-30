// Each element of an array literal that no overload takes is an error of its own.
export const words = new Set<string>([1, "a", 2]);
export const pairs = new Map<string, number>([["a", "b"]]);
export const bytes = new Uint8Array(["a", 1, "b"]);
export const query = new URLSearchParams([[1, "a"]]);
export const wrong = new Set<string>(1);

class Marked {}
Marked[Symbol.metadata]; // The library of the language does not have it yet.

type Pairs = string[][] | [string, string][] | Set<string> | string;
export const listed: Pairs = [["a", "b"], [1, "a"]];
