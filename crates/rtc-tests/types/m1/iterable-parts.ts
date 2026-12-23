// What an intersection with an iterable gives: inference reads its last member, and a loop all of them (007 T006).

interface Mark {
  mark: 1;
}
declare function first<T>(values: Iterable<T>): T;
declare const markThenText: Iterable<Mark> & string;
declare const textThenMark: string & Iterable<Mark>;
declare const beside: Iterable<Mark> & { size: 1 };
declare const counted: Iterable<Mark> & number;

const fromText: null = first(markThenText);
const fromMark: null = first(textThenMark);
const fromBeside: null = first(beside);
const fromCounted: null = first(counted);

for (const value of markThenText) {
  const each: null = value;
  void each;
}
const spread: null = [...textThenMark];
const [taken] = textThenMark;
const one: null = taken;

void [fromText, fromMark, fromBeside, fromCounted, spread, one];
