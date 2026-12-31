// milestone: M1
class Shape {
  static sides = 0;
}
class Square extends Shape {
  static override sides = 4;
}
function sidesOf(shape: { sides: number }): number {
  return shape.sides;
}
console.log(sidesOf({ sides: Square.sides }));
