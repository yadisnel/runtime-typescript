enum Size {
  Small = "s",
  Large = "l",
}
enum Place {
  First,
  Second,
}

type Prices = { [key in Size]: number };
const prices: Prices = { [Size.Small]: 1, ["l"]: 2 };
const wrong: Prices = { [Size.Small]: 1 };
const places: { 0: string; 1: string } = { [Place.First]: "a", [Place.Second]: 2 };

function read(size: Size): number {
  return prices[size] + prices[Size.Large];
}

const text: string = prices[Size.Small];
console.log(places[Place.First], text, wrong);
export { read };

interface Record1 {
  [Size.Small]: number;
  [Size.Large]: string;
}
const record: Record1 = { [Size.Small]: 1, [Size.Large]: "x" };
type Tagged = { [P in Place]: P extends Place.First ? { op: P; only: 1 } : { op: P } }[Place];

function only(tagged: Tagged): number {
  return tagged.op === Place.First ? tagged.only : 0;
}
export { record, only };

const FIRST = "first";
type Step = { kind: "first"; at: number } | { kind: "last"; end: string };
function step(value: Step): number | string {
  if (value.kind === FIRST) {
    return value.at;
  }
  return value.kind !== FIRST ? value.end : value.at;
}
export { step };
