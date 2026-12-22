// What the overloads and the members of a union tell a function written there about its parameters.
type Convert = { (text: string): string; (count: number): number };
const both: Convert = (value) => { throw new Error(String(value)); };
const read: Convert = (value) => {
  const flag: boolean = value;
  throw new Error(String(flag));
};
interface Rule {
  check: string;
  trim?: (depth: number) => void;
  length?: (depth: number) => void;
}
const named: string | Rule = { check: "", trim: (depth) => depth };
const more: (count: number) => void = (count, other) => {};
const defaulted: (count: number) => void = (count, other = 1) => {
  const text: string = count;
};
const rest: (count: number) => void = (count, ...others) => {
  const text: string = count;
};
export { both, read, named, more, defaulted, rest };
