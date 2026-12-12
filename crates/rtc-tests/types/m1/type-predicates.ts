function isText(value: unknown): value is string {
  return typeof value === "string";
}

function assertNumber(value: unknown): asserts value is number {
  if (typeof value !== "number") {
    throw new Error("not a number");
  }
}

function assertPresent(value: unknown): asserts value {
  if (value === undefined) {
    throw new Error("missing");
  }
}

class Shape {
  isCircle(): this is Circle {
    return this instanceof Circle;
  }
}

class Circle extends Shape {
  radius = 1;
}

export function guard(input: string | number): string {
  if (isText(input)) {
    return input;
  }
  const rest: string = input;
  return rest;
}

export function assertion(input: unknown): number {
  assertNumber(input);
  return input;
}

export function truthy(input: string | undefined): string {
  assertPresent(input);
  return input;
}

export function receiver(shape: Shape): number {
  if (shape.isCircle()) {
    return shape.radius;
  }
  return shape.radius;
}

function wrongType(value: number): value is string {
  return value > 0;
}

function wrongName(value: number): other is number {
  return value > 0;
}

export { wrongType, wrongName };
