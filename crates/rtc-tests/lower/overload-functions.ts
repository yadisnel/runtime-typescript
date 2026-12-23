// Functions with overloads: of the module, exported, with one signature, with fewer parameters, and that return nothing.
type Shown = string | number | boolean | undefined;
const lines: string[] = [];

function show(...values: Shown[]): void {
  lines.push(values.map((value) => `${value}`).join(" "));
}

function size(text: string): number;
function size(list: number[]): number;
function size(value: string | number[]): number {
  return value.length;
}

export function twice(value: number): number;
export function twice(value: string): string;
export function twice(value: number | string): number | string {
  return typeof value === "number" ? value * 2 : value + value;
}

function only(text: string): string;
function only(value: unknown): unknown {
  return typeof value === "string" ? `only ${value}` : value;
}

function area(side: number): number;
function area(width: number, height: number): number;
function area(width: number, height?: number): number {
  return width * (height ?? width);
}

function note(text: string): void;
function note(code: number): number;
function note(value: string | number): number | undefined {
  if (typeof value === "string") {
    show("noted", value);
    return undefined;
  }
  return value + 1;
}

function fail(kind: "loud"): never;
function fail(kind: "quiet"): undefined;
function fail(kind: "loud" | "quiet"): undefined {
  if (kind === "loud") throw new Error("loud");
  return undefined;
}

export default function chosen(first: string): string;
export default function chosen(first: number, second: number): number;
export default function chosen(first: string | number, second?: number): string | number {
  return typeof first === "string" ? `${first}!` : first - (second ?? 0);
}

class Point {
  constructor(readonly x: number, readonly y: number) {}
}
class Circle {
  constructor(readonly radius: number) {}
}
function moved(shape: Point): Point;
function moved(shape: Circle): Circle;
function moved(shape: Point | Circle): Point | Circle {
  return shape instanceof Point ? new Point(shape.x + 1, shape.y) : new Circle(shape.radius + 1);
}

function optional(found: true): string;
function optional(found: false): undefined;
function optional(found: boolean): string | undefined;
function optional(found: boolean): string | undefined {
  return found ? "yes" : undefined;
}

export function run(): string {
  show(size("four"), size([1, 2]));
  show(twice(4) / 2, twice("ab").length, twice("ab"));
  show(only("one").length);
  show(area(3), area(3, 4));
  note("this");
  show(note(1) / 2);
  show(fail("quiet"));
  try {
    fail("loud");
  } catch (error) {
    show(error instanceof Error && error.message);
  }
  show(moved(new Point(1, 2)).x, moved(new Circle(3)).radius);
  show(chosen("a").length, chosen(5, 2) + 1);
  const coin: boolean = size("") === 0;
  show(optional(true).length, optional(false), optional(coin));
  return lines.join(" | ");
}
