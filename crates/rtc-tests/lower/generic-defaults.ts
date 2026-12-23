// A generic function that is the default of a parameter or of a part of a pattern has the signature of its place.
function same<T>(a: T, b: T): boolean {
  return a === b;
}

function count<T>(items: T[], wanted: T, by: (a: T, b: T) => boolean = same): number {
  let found = 0;
  for (const item of items) {
    if (by(item, wanted)) found += 1;
  }
  return found;
}

function fixed({ by = (same) }: { by?: (a: string, b: string) => boolean }): boolean {
  return by("a", "a");
}

export function run(): string {
  const words = ["a", "b", "a"];
  const other = count(words, "a", (a, b) => a !== b);
  return `${count([1, 2, 2], 2)} ${count(words, "a")} ${other} ${fixed({})} ${fixed({ by: () => false })}`;
}
