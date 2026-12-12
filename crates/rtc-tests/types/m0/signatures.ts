interface Shape {
  name;
  area(scale): number;
  grow(...steps): void;
  label?: string;
}
type Point = { x; y: number };
function overload(a: number): number;
function overload(a: string): string;
function overload(a: number | string): number | string {
  return a;
}
function missing(a: number): number;
function declared();
const fine: Shape = { name: 1, area: (s: number) => s, grow: () => undefined };
export { fine, overload };
export type { Point };
