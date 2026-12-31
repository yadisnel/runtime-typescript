// An enum as an object: that of one with numbers has the names by their values too, and its values are of both types.

enum Level {
  Low,
  High = 5,
}

enum Tone {
  Warm = "warm",
  Cold = "cold",
}

enum Mixed {
  One = 1,
  Two = "two",
}

function shown(value: string | Level): string {
  return typeof value === "number" ? `number ${value + 1}` : `text ${value.toUpperCase()}`;
}

function told(value: Mixed): string {
  switch (typeof value) {
    case "number":
      return `number ${value - 1}`;
    case "string":
      return `text ${value.length}`;
  }
}

export function run(): string {
  const levels = Object.values(Level).filter((value) => typeof value === "number");
  const names = Object.values(Level).filter((value) => typeof value === "string");
  const pairs = Object.entries(Level).map(([key, value]) => `${key}=${value}`);
  const mixed = Object.values(Mixed).map((value) => `${typeof value}:${value}`);
  const tones: Tone[] = Object.values(Tone);
  return [
    levels.map((level) => level + 1).join(),
    names.join(),
    pairs.join(),
    mixed.join(),
    tones.map((tone) => tone === Tone.Cold).join(),
    Object.keys(Level).join(),
    Level[Level.High] ?? "",
    [shown(Level.High), shown("a"), told(Mixed.One), told(Mixed.Two)].join(),
  ].join("\n");
}
