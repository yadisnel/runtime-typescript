// Assigned by a pattern to a member of `super`: the setter of the superclass gets the value.
interface Point {
  x: number;
}
class Base {
  held: Point | undefined = undefined;
  set last(value: Point) {
    this.held = value;
  }
}
class Derived extends Base {
  take(points: Point[]): void {
    [super.last = { x: 1 }] = points;
  }
}
const shared = new Derived();
// The server calls it for each request.
export function fetch(): number {
  shared.take([]);
  return shared.held?.x ?? 0;
}
