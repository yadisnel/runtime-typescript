function same<T>(value: T): T {
  return value;
}

function second<A, B>(first: A, other: B): B {
  return other;
}

function mapped<T, U>(values: readonly T[], change: (value: T) => U): U[] {
  return values.map(change);
}

function twice<T>(values: readonly T[]): T[] {
  return mapped(mapped(values, same), same);
}

export function run(): string {
  const lines: string[] = [];
  lines.push([1, 2, 3].map(same).join(" "));
  lines.push(["a", "b"].map(second).join(" "));
  lines.push(twice([true, false]).join(" "));
  lines.push(twice(["x", "y"]).join(" "));
  const missing: string[] | undefined = lines.length > 9 ? undefined : ["p", "q"];
  lines.push(missing?.map(same).join(" ") ?? "none");
  lines.push(["1.5", "2x"].map(parseFloat).join(" "));
  lines.push(["1", "2", "3"].map((text) => parseInt(text)).join(" "));
  return lines.join("\n");
}
