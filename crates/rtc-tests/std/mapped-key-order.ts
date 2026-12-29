// The keys of a mapped type come out in the order its type writes them, which is not that of the alphabet (JD-011).

enum Color {
  Red = "red",
  Green = "green",
  Blue = "blue",
}

type Field = "name" | "id" | "at";
type Named = Record<Field, number>;
type Mapped = { [K in "zone" | "kind" | "area"]: string };
type Painted = { [K in Color]: number };
type Kept = Pick<Named, "name" | "id">;
type Renamed = { [K in keyof Kept as `to-${K}`]: number };

export function run(): string {
  const named: Named = { name: 1, id: 2, at: 3 };
  const mapped: Mapped = { zone: "z", kind: "k", area: "a" };
  const painted: Painted = { [Color.Red]: 1, [Color.Green]: 2, [Color.Blue]: 3 };
  const kept: Kept = { name: 1, id: 2 };
  const renamed: Renamed = { "to-name": 1, "to-id": 2 };
  const spread = { ...named, more: 4 };
  const { name, ...rest } = named;
  return [
    Object.keys(named).join(),
    JSON.stringify(named),
    Object.entries(named)
      .map(([key, value]) => `${key}=${value}`)
      .join(),
    Object.values(mapped).join(),
    JSON.stringify(mapped),
    Object.keys(painted).join(),
    JSON.stringify(painted),
    JSON.stringify(kept),
    JSON.stringify(renamed),
    JSON.stringify(spread),
    `${name} ${JSON.stringify(rest)}`,
  ].join("\n");
}
