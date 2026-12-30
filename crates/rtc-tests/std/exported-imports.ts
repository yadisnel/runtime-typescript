// A module that exports what it imports: the type of the name is the one of the module that declares it, whose default
// expression has none until that module is checked.
// @filename: base.ts
export default { card: "a", size: 2 };

// @filename: once.ts
import base from "./base.ts";
export { base };

// @filename: twice.ts
import { base } from "./once.ts";
export { base as again };

// @filename: from.ts
export { default as direct } from "./base.ts";

// @filename: main.ts
import { base } from "./once.ts";
import { again } from "./twice.ts";
import { direct } from "./from.ts";

export function run(): string {
  const all = { base };
  const other: typeof base = { card: "b", size: 3 };
  return `${base.card} ${again.size + 1} ${direct.card} ${all.base.size * 2} ${base === again} ${other.card}`;
}
