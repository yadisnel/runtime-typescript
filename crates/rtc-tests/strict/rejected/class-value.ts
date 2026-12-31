// milestone: M1
class Shape {
  static sides = 0;
}
class Square extends Shape {
  static override sides = 4;
}
function sidesOf(shape: typeof Shape): number {
  return shape.sides;
}
console.log(sidesOf(Square));
