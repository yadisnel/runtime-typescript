// A primitive where all the properties are optional: the members that it has must be of their types.
interface Options {
  trim?: boolean;
  quote?: string;
}
interface Sized {
  length?: number;
}

const text: Options = "x";
const sized: Sized = "x";
const list: Sized = [1];
const wrong: { length?: string } = [1];
const fixed: { toFixed?: number } = 2;
const own: { toFixed?: (digits?: number) => string } = 2;

export const all = [text, sized, list, wrong, fixed, own];
