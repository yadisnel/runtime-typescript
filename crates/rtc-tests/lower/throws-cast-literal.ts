// @throws: rt_cast_fail: { kind: "circle"; size: number; }
type Figure = { kind: "circle"; size: number } | { kind: "square"; size: number };

function radius(figure: Figure): number {
  return (figure as { kind: "circle"; size: number }).size;
}

export function run(): string {
  return `${radius({ kind: "circle", size: 1 })} ${radius({ kind: "square", size: 2 })}`;
}
