// `keyof` gives the names of a type in the order it declares them.

interface Sizes {
  wide: number;
  tall: number;
  deep?: number;
}

type Moved = { zone: string } & { area: string };

function copied(sizes: Record<keyof Sizes, number>): string {
  return JSON.stringify({ ...sizes });
}

function moved(parts: { [K in keyof Moved]: string }): string {
  return JSON.stringify({ ...parts });
}

function picked(parts: Record<Exclude<keyof Sizes, "tall">, boolean>): string {
  return Object.keys(parts).join();
}

export function run(): string {
  return [
    copied({ wide: 1, tall: 2, deep: 3 }),
    moved({ zone: "z", area: "a" }),
    picked({ wide: true, deep: false }),
  ].join("\n");
}
