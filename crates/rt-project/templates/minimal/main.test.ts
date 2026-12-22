import { expect, test } from "rt:test";

import app from "../src/main";

test("greets", async () => {
  const response = app.fetch(new Request("http://localhost/"));
  expect(response.status).toBe(200);
  expect(await response.text()).toBe("Hello from rt\n");
});

test("says that it is well", async () => {
  const response = app.fetch(new Request("http://localhost/health"));
  expect(await response.json()).toEqual({ ok: true });
});
