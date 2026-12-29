// `x = x + 1` reads as `x += 1`: the variable takes any number, whatever literals its type has.
type Level = 1 | 2 | 3;

export function climb(level: Level, text: "a" | "b", whole: 1n): (number | string | bigint)[] {
  level = level + 1;
  level = (level * 2) / 3;
  level = 7 % 4;
  level = 2 ** 2;
  level = 1 << 1;
  level = 8 >> 1;
  level = 8 >>> 1;
  text = text + "c";
  whole = whole * 2n;
  (level) = level - 1;
  return [level, text, whole];
}

export function refused(level: Level, held: { level: Level }, flag: true, other: number): Level {
  level = 1 | 2;
  level = 3 & 1;
  level = -level;
  level = other;
  level = (level + 1) as number;
  held.level = held.level + 1;
  held["level"] = 1 + 1;
  flag = 1 < other;
  level = "a" + "b";
  const next: Level = other + 1;
  level = 5;
  return next;
}

enum Mode {
  Off,
  On,
}

export function turn(mode: Mode): Mode {
  mode = mode + 1;
  mode = 7;
  return mode;
}
