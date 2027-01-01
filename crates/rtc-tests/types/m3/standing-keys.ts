class Box<T> {
  constructor(readonly held: T) {}
}
type Made = InstanceType<typeof Box<string>>;
const made: Made = new Box("a");
const wrong: Made = new Box(1);
const length: number = made.held.length;

class Quiet extends Error {
  override get message(): string {
    return "quiet";
  }
}
class Plain {
  name = "plain";
}
class Shown extends Plain {
  override get name(): string {
    return "shown";
  }
}

type OfText = keyof string;
const text: OfText = "length";
const place: OfText = 5;
const noText: OfText = "size";
type OfBoth = keyof (string | number);
const both: OfBoth = "toString";
const noBoth: OfBoth = "length";
type OfFlag = keyof boolean;
const flag: OfFlag = "valueOf";
const noFlag: OfFlag = "toString";
type OfNumber = keyof 5;
const digits: OfNumber = "toFixed";
const noDigits: OfNumber = 1;

export { both, digits, flag, length, noBoth, noDigits, noFlag, noText, place, Quiet, Shown, text, wrong };
