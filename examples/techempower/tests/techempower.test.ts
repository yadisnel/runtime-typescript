import { expect, test } from "rt:test";

import { page } from "../src/fortunes.ts";
import { chance, countOf } from "../src/worlds.ts";

test("the count of the queries is from 1 to 500", () => {
  const asked = [null, "", "x", "0", "-1", "1.5", "20", "500", "501", "99999999999"];
  expect(asked.map(countOf)).toEqual([1, 1, 1, 1, 1, 1, 20, 500, 500, 1]);
});

test("a row taken at random is in the table", () => {
  for (let turn = 0; turn < 1000; turn += 1) {
    const id = chance();
    expect(id >= 1 && id <= 10_000).toBe(true);
  }
});

test("the page has the fortunes in order, and nothing in them is markup", () => {
  const html = page([{ id: 2, message: "<script>" }, { id: 1, message: "Zebra" }]);
  expect(html).toContain("<td>2</td><td>&lt;script&gt;</td>");
  expect(html).toContain("<td>0</td><td>Additional fortune added at request time.</td>");
  expect(html.indexOf("&lt;script") < html.indexOf("Additional")).toBe(true);
  expect(html.indexOf("Additional") < html.indexOf("Zebra")).toBe(true);
});
