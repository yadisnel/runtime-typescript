import { expect, test } from "rt:test";

import { Slots } from "../src/lib/slots.ts";

const LONG = 10_000;

test("what has no place waits for its turn", async () => {
  const slots = new Slots(1);
  const seen: string[] = [];
  const gate = Promise.withResolvers<void>();
  const first = slots.run(
    async () => {
      await gate.promise;
      seen.push("first");
    },
    LONG,
  );
  const rest = ["second", "third"].map((name) =>
    slots.run(
      async () => {
        seen.push(name);
      },
      LONG,
    ));
  expect(await slots.run(async () => "late", 1)).toBeNull();
  expect(seen).toEqual([]);
  gate.resolve();
  await Promise.all([first, ...rest]);
  expect(seen).toEqual(["first", "second", "third"]);
});

test("what fails leaves its place", async () => {
  const slots = new Slots(1);
  const failed = await slots.run(
    async () => {
      throw new Error("no");
    },
    1,
  ).catch(() => "failed");
  expect(failed).toBe("failed");
  expect(await slots.run(async () => 7, 1)).toEqual({ value: 7 });
});
