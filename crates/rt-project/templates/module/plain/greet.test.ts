import { expect, test } from "rt:test";

import { greet } from "../src/mod";
import { NAMES } from "../src/testing";

test("greets a person by the name", () => {
  expect(greet(NAMES[0])).toBe("Hello, Ada");
});
