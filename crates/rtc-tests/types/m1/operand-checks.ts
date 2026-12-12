const pair: [number, string] = [1, "a"];
const third = pair[2];
const [first, second, extra] = pair;
const empty = <[]>[];
const none = empty[0];

function kinds(value: number | string, other: string | object): boolean {
  return value instanceof Object || other instanceof Object;
}

function order(small: 1 | 3, flag: boolean, text: string, date: Date, later: Date): boolean {
  const fine = small < 2 && date < later;
  const mixed = small < flag;
  const words = text >= small;
  return fine || mixed || words;
}

const keys = {
  1: "one",
  [1]: "again",
  "-1": "minus",
  [-1]: "minus again",
  "+1": "plus",
  [+1]: "plus is one",
};

export { third, first, second, extra, none, kinds, order, keys };

function plain(): number {
  return 1;
}
function tag(parts: TemplateStringsArray, value: number): string {
  return `${parts.length}${value}`;
}
const made = new plain();
const notClass = new "text"();
const tagged = tag`a${1}b`;
const badTag = "text"`a${1}b`;
export { made, notClass, tagged, badTag };
