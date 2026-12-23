// The accessors of a literal, which cannot declare `this`, read the one they write, and a setter returns nothing.
interface Source {
  size: number;
}
interface Target {
  label: string;
}
export const linked = {
  size: 1,
  get wide(this: Source) {
    return this.size;
  },
  set wide(this: Target, value) {
    this.label = "x";
    this.size = value;
  },
};
export class Box {
  set width(value: number): number {}
}
interface Keys {
  [absent];
}
export type Held = Keys;
