import { describe, test } from "rt:test";
const list = { skip: (n: number): number => n };
describe("a", () => {
  test("b", () => {
    list.skip(1);
  });
});
