import { expect, test } from "rt:test";

test("writes a snapshot", () => {
  expect("a text").toMatchSnapshot();
});
