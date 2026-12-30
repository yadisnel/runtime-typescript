import { expect, test } from "rt:test";

import {
  compareVersions,
  highest,
  identityOf,
  isRequirement,
  parseVersion,
} from "../src/lib/versions.ts";

/** Versions in their order. */
const IN_ORDER = [
  "0.0.1",
  "0.9.0",
  "1.0.0-0",
  "1.0.0-2",
  "1.0.0-10",
  "1.0.0-alpha",
  "1.0.0-alpha.1",
  "1.0.0-alpha.beta",
  "1.0.0-beta",
  "1.0.0-rc.1",
  "1.0.0",
  "1.0.1",
  "1.2.0",
  "1.10.0",
  "2.0.0",
  "18446744073709551615.0.0",
];

function order(a: string, b: string): number {
  const [first, second] = [parseVersion(a), parseVersion(b)];
  if (first === null || second === null) {
    throw new Error(`\`${a}\` or \`${b}\` is no version`);
  }
  return Math.sign(compareVersions(first, second));
}

test("the versions have the order of Semantic Versioning", () => {
  for (const [at, one] of IN_ORDER.entries()) {
    for (const [other, two] of IN_ORDER.entries()) {
      expect(order(one, two)).toBe(Math.sign(at - other));
    }
  }
});

test("what follows + makes no other version", () => {
  expect(order("1.0.0+a", "1.0.0+b")).toBe(0);
  const version = parseVersion("1.0.0-rc.1+a-b.7");
  expect(version === null ? "" : identityOf(version)).toBe("1.0.0-rc.1");
});

test("a text that is no version is refused", () => {
  for (const text of [
    "",
    "1",
    "1.0",
    "1.0.0.0",
    "01.0.0",
    "1.0.0-",
    "1.0.0-01",
    "1.0.0-a..b",
    "1.0.0+",
    "v1.0.0",
    " 1.0.0",
    "1.0.x",
    "18446744073709551616.0.0",
    `1.0.0-${"a".repeat(128)}`,
  ]) {
    expect(parseVersion(text)).toBeNull();
  }
});

test("the highest version has no label while there is another one", () => {
  expect(highest(["1.0.0", "2.0.0-rc.1", "1.10.0", "1.9.0"])).toBe("1.10.0");
  expect(highest(["2.0.0-rc.1", "2.0.0-rc.2"])).toBe("2.0.0-rc.2");
  expect(highest([])).toBeNull();
});

test("a requirement is one that rt reads", () => {
  for (const text of [
    "1.4.0",
    "=1.4.0",
    "1.4",
    "1.4.x",
    "1",
    "*",
    "^2.1",
    "~2.1.3",
    ">=1.2",
    ">= 2.0.0 < 2.1.3",
    "<=2.0.0 || >3",
    "^1.0.0-rc.1",
  ]) {
    expect(isRequirement(text)).toBe(true);
  }
  for (const text of ["", "||", "1 ||", "new", "1.x.2", "1.2.3.4", ">", "=>1", "1,2", "^^1"]) {
    expect(isRequirement(text)).toBe(false);
  }
});
