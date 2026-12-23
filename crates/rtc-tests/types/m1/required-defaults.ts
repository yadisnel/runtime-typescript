// A parameter with a default before one that must be given must be given too, `undefined` for its default.
function area(width: number, height = 1, depth: number): number {
  return width * height.toFixed().length * depth;
}
area(1, 2);
area(1);
area(1, undefined, 3);
area(1, 2, undefined);
interface Shape {
  draw(): void;
}
export class Square implements Shape {
  draw(scale = 1, name: string): void {
    name.repeat(scale);
  }
}
const mixed = (b = 0, c: number, d = 1, e?: string): string => `${b + c + d}${e}`;
mixed(1);
mixed(undefined, 2);
export const given: Parameters<typeof mixed> = [undefined, 1];
class Range {
  constructor(from = 0, to: number) {
    from.toFixed();
    to.toFixed();
  }
}
new Range(1);
new Range(undefined, 1);
