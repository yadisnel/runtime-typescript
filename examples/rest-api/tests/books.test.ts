import { expect, test } from "rt:test";

import { type Filter, search } from "../src/books.ts";

function titles(filter: Filter): string {
  return search(filter).map((book) => book.title).join(", ");
}

test("each filter is optional", () => {
  expect(search({}).length).toBe(3);
  expect(titles({ from: 1974 })).toBe("Kindred, The Dispossessed");
  expect(titles({ author: "ursula-k-le-guin" })).toBe("A Wizard of Earthsea, The Dispossessed");
});

test("two filters go together", () => {
  expect(titles({ author: "ursula-k-le-guin", from: 1970 })).toBe("The Dispossessed");
  expect(titles({ author: "nobody" })).toBe("");
});
