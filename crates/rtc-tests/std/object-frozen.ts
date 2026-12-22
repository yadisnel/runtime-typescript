interface Point {
  readonly x: number;
  readonly inner: { readonly y: number };
}

function isKept(value: unknown): string {
  return Object.isFrozen(value) ? "frozen" : "free";
}

export function run(): string {
  const free: Point = { x: 1, inner: { y: 2 } };
  const frozen = Object.freeze({ x: 1, inner: { y: 2 } });
  const list = Object.freeze([1, 2]);
  const literal = { x: 1 } as const;
  const either: Point | string = list.length > 1 ? frozen : "text";
  const lines = [
    `${Object.isFrozen(free)} ${Object.isFrozen(frozen)} ${Object.isFrozen(frozen.inner)}`,
    `${Object.isFrozen(list)} ${Object.isFrozen([1])} ${Object.isFrozen(literal)}`,
    `${Object.isFrozen(either)} ${Object.isFrozen("text")} ${Object.isFrozen(5)}`,
    `${isKept(free)} ${isKept(frozen)} ${isKept(null)} ${isKept(list)}`,
    `${Object.freeze(free) === free} ${isKept(free)} ${list.join()} ${frozen.x}`,
  ];
  return lines.join("\n");
}
