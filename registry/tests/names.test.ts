import { expect, test } from "rt:test";

import { fullName, isReserved, isWord, partsOf, skeleton } from "../src/lib/names.ts";

test("a name has lower case letters, digits and hyphens, and starts with a letter", () => {
  expect(["a", "dates", "my-dates2"].every(isWord)).toBe(true);
  expect(["", "Dates", "2dates", "-a", "a_b", "a/b", "dátes", "a".repeat(65)].some(isWord)).toBe(
    false,
  );
});

test("names that look the same have the same skeleton", () => {
  const pairs: [string, string][] = [
    ["rt-team", "rtteam"],
    ["google", "g00gle"],
    ["paypal", "paypa1"],
    ["modern", "modem"],
    ["wave", "vvave"],
    ["mail", "mall"],
  ];
  for (const [one, other] of pairs) {
    expect(skeleton(one)).toBe(skeleton(other));
  }
  expect(skeleton("dates")).not.toBe(skeleton("dares"));
});

test("the names of rt belong to the registry", () => {
  expect(["rt", "std", "rt-team", "r-t", "5td"].every(isReserved)).toBe(true);
  expect(["art", "acme", "rtx"].some(isReserved)).toBe(false);
});

test("a whole name has its scope and its name", () => {
  expect(partsOf(fullName("acme", "dates"))).toEqual({ scope: "acme", name: "dates" });
  for (const text of ["dates", "acme/dates", "@acme", "@acme/", "@acme/a/b", "@Acme/dates"]) {
    expect(partsOf(text)).toBeNull();
  }
});
