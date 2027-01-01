// Written in a static member, by the name of the class or by a variable with the class: it lives as long as the class.
interface Point {
  x: number;
}
class Shared {
  static first: Point | undefined = undefined;
  static second: Point | undefined = undefined;
  static held: Point | undefined = undefined;
  static set third(value: Point) {
    Shared.held = value;
  }
}
// The server calls it for each request.
export function fetch(): number {
  Shared.first = { x: 1 };
  const same = Shared;
  same.second = { x: 2 };
  Shared.third = { x: 3 };
  return (Shared.first?.x ?? 0) + (Shared.second?.x ?? 0) + (Shared.held?.x ?? 0);
}
