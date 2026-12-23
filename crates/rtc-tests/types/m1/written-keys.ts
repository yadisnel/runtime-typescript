// What `object[key]` names in a function, a class, a list and a text, and which computed names a class takes (007 T006).

const names = { "short name": "a", inner: { long: "b" } } as const;
function tagged(): number {
  return 1;
}
tagged[names.inner.long] = "tag";
const tag: string = tagged.b;
tagged[names["short name"]] = "other";
tagged["none"];
tagged["name"].trim();

let loose = (): number => 1;
loose["extra"] = 1;

class Counter {
  static total = 0;
  [names.inner.long] = 1;
  ["plain"] = 2;
  ["short" as "short"] = 3;
  [names["short name"]] = 4;
}
const counter = new Counter();
const known: number = counter.b + counter.plain;
counter.a;
Counter["total"] = 1;
Counter["missing"];

const list = [1, 2];
list["1"] = 3;
list["first"] = 3;
let word = "text";
word["0"] = "T";
word["length"] = 2;
word["first"] = "T";

interface Callable {
  (): void;
  note: string;
}
declare const either: Callable | { other: number };
either["note"];

void [tag, known, loose, word];
