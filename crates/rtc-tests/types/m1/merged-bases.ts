// An interface of a class's name gives the class members and base types.
interface Base {
  a: number;
}
export class Nothing extends null {} // The interface below has a base.
export interface Nothing extends Base {}
export class Alone extends null {}
export interface Alone {
  b: number;
}
abstract class Shape {
  abstract area: number;
  abstract draw(): void;
}
class Square extends Shape {}
interface Square {
  area: number;
  draw(): void;
}
class Circle extends Shape {} // Nothing gives it `draw`.
interface Sized {
  area: number;
}
interface Circle extends Sized {}
class Line extends Shape {
  draw(): void {}
}
interface Named {
  area: string;
}
interface Line extends Named {} // The class above has a number.
export const made = [new Square(), new Circle(), new Line()];

class Owner {
  protected key = "a";
}
interface Keyed extends Owner {
  size: number;
}
export class Heir extends Owner implements Keyed {
  override key = "b"; // It may make public what it inherits.
  size = 1;
}
export class Stranger implements Keyed {
  key = "b";
  size = 1;
}
export class Quiet extends Owner implements Keyed {
  size = 1; // Its `key` stays protected, as in the interface.
}
