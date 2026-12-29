// Tuples with elements after the rest element: `[...string[], number]` ends with a number whatever it has before.
type Ended = [...string[], number];
const one: Ended = [1];
const three: Ended = ["a", "b", 1];
const none: Ended = [];
const wrongEnd: Ended = ["a", "b"];
const wrongStart: Ended = [true, 1];
type Between = [boolean, ...string[], number, null];
const short: Between = [true, null];
const least: Between = [true, 1, null];
const wrongFirst: Between = ["a", 1, null];

declare let ended: Ended;
declare let pair: [string, number];
declare let list: (string | number)[];
declare let begun: [string, ...string[], number];
declare let longer: [...string[], string, number];
declare let numbers: [...number[], number];
ended = pair;
ended = begun;
ended = longer;
list = ended;
ended = list;
pair = ended;
begun = ended;
longer = ended;
ended = numbers;
numbers = ended;

const first: null = ended[0];
const second: null = ended[1];
const size: null = ended.length;
const shown: null = ended;
const [start, ...others] = three;
const left: null = others;
for (const each of ended) {
  const value: null = each;
  void value;
}
const more: [...string[], number, boolean] = [...ended, true];
const swapped: [...string[], boolean, number] = [...ended, true];

function takes(...given: Ended): void {
  const all: null = given;
  void all;
}
takes(1);
takes("a", "b", 1);
takes();
takes("a", "b");
takes("a", 1, 2);
takes(...ended);
takes(...list);

type Last<T> = T extends [...string[], infer N] ? N : 0;
type Before<T> = T extends [...infer S, number] ? S : 0;
const last: Last<Ended> = "a";
const before: null = null! as Before<Ended>;
const beforePair: null = null! as Before<["a", 1]>;

type Boxed<T> = { [K in keyof T]: { value: T[K] } };
declare const boxed: Boxed<Ended>;
const boxedShown: null = boxed;
declare const partial: Partial<Ended>;
const partialShown: null = partial;
declare const fixed: Readonly<Ended>;
const fixedShown: null = fixed;

void [one, none, wrongEnd, wrongStart, short, least, wrongFirst, first, second, size, shown, start, left, more];
void [swapped, last, before, beforePair, boxedShown, partialShown, fixedShown];
