import { expect, test } from "rt:test";

import { addItem } from "../src/mod";
import { storeWith } from "../src/testing";

test("keeps an item without the spaces around its name", () => {
  const store = storeWith("one");
  addItem(store, "2", "  two ");
  expect(store.find("2")).toEqual({ id: "2", name: "two" });
});

test("does not keep an item without a name", () => {
  const store = storeWith();
  expect(addItem(store, "1", " ")).toBe(undefined);
  expect(store.find("1")).toBe(undefined);
});
