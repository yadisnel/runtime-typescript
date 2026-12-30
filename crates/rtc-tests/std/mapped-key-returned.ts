// What a generic function returns has the names that `Exclude` and `Extract` leave in the order they are written in.

function without<K extends string>(given: Record<Exclude<K, "gone">, number>): Record<Exclude<K, "gone">, number> {
  return given;
}

function only<K extends string>(given: Record<Extract<K, "head" | "body" | "tail">, number>) {
  return given;
}

export function run(): string {
  const left = without<"gone" | "third" | "first" | "second">({ third: 3, first: 1, second: 2 });
  const kept = only<"tail" | "other" | "head">({ tail: 9, head: 0 });
  return `${JSON.stringify({ ...left })} ${JSON.stringify({ ...kept })}`;
}
