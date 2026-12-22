import { describe, test } from "rt:test";
test.skip("a", () => undefined); // finds lint::test-skip
test.only("b", () => undefined); // finds lint::test-skip
describe.skip("c", () => undefined); // finds lint::test-skip
test("d", (t) => {
  t.skip("not here"); // finds lint::test-skip
});
