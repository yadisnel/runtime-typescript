// milestone: M1
// Keys in the order of the declaration, and what the compiler knows of an object.
class Point {
  y: number;
  x: number;
  constructor(x: number, y: number) {
    this.y = y;
    this.x = x;
  }
}
const point = new Point(1, 2);
console.log(Object.keys(point).join(), Object.values(point).join(), Object.entries(point).map((e) => e.join(":")).join());
console.log(Object.hasOwn(point, "x"), Object.is(-0, 0), Object.is(NaN, NaN));
const fixed = Object.freeze({ a: 1 });
console.log(Object.isFrozen(fixed), Object.isFrozen(point), fixed.a);
function area(width: number, height: number): number {
  return width * height;
}
console.log(area.name, area.length, area.call(undefined, 2, 3), area.apply(undefined, [3, 4]), area.bind(undefined, 5)(6));
