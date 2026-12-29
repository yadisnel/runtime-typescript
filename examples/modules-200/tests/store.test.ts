import { expect, test } from "rt:test";

import { score000, Store000 } from "../src/lib/m000.ts";

test("a module keeps its records and gives them by their score", () => {
  const store = new Store000();
  store.add({ id: 1, name: "ab", tags: ["a"] });
  store.add({ id: 2, name: "c", tags: [], weight: 10 });
  expect(score000({ id: 1, name: "ab", tags: ["a"] })).toBe(39);
  expect(store.ranked().map(({ item, score }) => `${item.id}: ${score}`).join(", ")).toBe(
    "2: 630, 1: 39",
  );
  expect(store.describe(1)).toBe("ab (medium) [a]");
  expect(store.describe(9)).toBe("module 0: no item 9");
});
