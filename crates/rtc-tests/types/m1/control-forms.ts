// @filename: source.ts
const spaced = 1;
export { spaced as "spaced name" };
// @filename: main.ts
export { "spaced name" as spaced } from "./source";
const methodKey = "m";
class Shapes {
  first(): void;
  first(): void;
  [methodKey](): void;
  untyped();
  get value(): number {
    return 1;
  }
}
function arrays(): number {
  const [a, b] = [...[1, 2]];
  let late!: number;
  return a + b + late;
}
function breaks(flag: boolean): number {
  while (true) {
    if (flag) {
      break;
    }
  }
  outer: while (true) {
    try {
      break outer;
    } catch {
      break;
    }
  }
  return 1;
}
function abrupt(flag: boolean): number {
  if (flag) {
    return 1;
  } else {
    throw new Error("no");
  }
}
function withHandler(): number {
  try {
    const value = 1;
  } catch {
    return 2;
  }
  return 3;
}
export { Shapes, arrays, breaks, abrupt, withHandler };
