class Keys {
  [missingKey]: string;
  [otherKey](): void {}
}
interface Shape {
  [unknownSymbol]: number;
}
class Widget implements Absent {}
interface Child extends Nowhere {}
for (target of [1, 2]) {
}
let assigned: number;
for (assigned of [1, 2]) {
}
export { Keys, Widget, assigned };
export type { Shape, Child };
