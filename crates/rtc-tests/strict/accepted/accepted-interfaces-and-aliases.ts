// milestone: M0
interface Point {
  readonly x: number;
  readonly y: number;
}

interface Labeled extends Point {
  label: string;
}

type Pair = { first: Point; second: Point };

function distance(p: Pair): number {
  const dx = p.second.x - p.first.x;
  const dy = p.second.y - p.first.y;
  return Math.sqrt(dx * dx + dy * dy);
}

function main(): void {
  const a: Point = { x: 0, y: 0 };
  const b: Labeled = { x: 3, y: 4, label: "b" };
  console.log(distance({ first: a, second: b }));
  console.log(b.label, b.x, b.y);
}

main();
