// The accessors of an interface or a type literal are its properties: a getter alone is read-only, and an accessor
// needs a type of its own or that of its pair (TS7032, TS7033).
interface Shape {
  get area(): number;
  get side(): number;
  set side(value: number);
  set label(value: string);
  get unit();
  set unit(value: string);
}
type Pair = { get first(): number; set first(value: number) };
interface Untyped {
  get read();
  set written(value);
}
export function use(shape: Shape, pair: Pair, untyped: Untyped): string {
  shape.area = 1;
  shape.side = 2;
  shape.label = "x";
  shape.unit = 3;
  pair.first = 1;
  const wrong: string = shape.side;
  const label: string = shape.label;
  return wrong + label + String(untyped);
}
export const whole: Pair = { first: 1 };
export const empty: Pair = {};

// A setter without a getter does not take its type from the context.
export const target: { size: number } = {
  set size(value) {
    String(value);
  },
};
export const paired = {
  get size() {
    return 1;
  },
  set size(value) {
    value.toFixed();
  },
  set typed(value: number) {
    value.toFixed();
  },
};
export class Holder {
  set #hidden(value) {
    String(value);
  }
  set [`na` + "me"](value) {
    String(value);
  }
  set parts([first]) {
    String(first);
  }
  fill(): void {
    this.#hidden = 1;
  }
}
