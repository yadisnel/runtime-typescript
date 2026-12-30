// A value whose type is an abstract constructor is a class, which is a function.

abstract class Shape {
  abstract readonly sides: number;

  shown(): string {
    return `${this.sides} sides`;
  }
}

class Square extends Shape {
  override readonly sides = 4;
}

type AnyShape = abstract new () => Shape;

const names: string[] = [];

function added(_value: new () => Shape, context: ClassDecoratorContext): void {
  context.addInitializer(() => {
    names.push(context.name ?? "none");
  });
}

@added
class Triangle extends Shape {
  override readonly sides = 3;
}

function kind(of: AnyShape | string): string {
  return typeof of;
}

function called(on: (this: AnyShape) => string): string {
  return on.call(Square);
}

export function run(): string {
  const list: AnyShape[] = [Shape, Square, Triangle];
  return [
    names.join(),
    `${kind(Shape)} ${kind("a")}`,
    `${list.indexOf(Square)} ${list.includes(Triangle)}`,
    called(function (): string {
      return `${this === Square}`;
    }),
    new Triangle().shown(),
  ].join("; ");
}
