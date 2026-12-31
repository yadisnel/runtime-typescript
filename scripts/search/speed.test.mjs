// The speed of two small pages: one that has all it needs, and one that a script keeps busy and moves.

import assert from "node:assert/strict";
import { createServer } from "node:http";
import { test } from "node:test";

import { WHOLE } from "./check.mjs";
import { speedOf } from "./speed.mjs";

const RIGHT = "<!DOCTYPE html><html lang=\"en\"><title>Shapes</title><h1>Shapes</h1></html>";
const SLOW = `<!DOCTYPE html><html lang="en"><title>Shapes</title><div id="top"></div><h1>Shapes</h1><script>
  setTimeout(() => {
    document.querySelector("#top").style.height = "400px";
    const end = performance.now() + 1500;
    while (performance.now() < end);
  }, 300);
</script></html>`;

/** The speed of a site with this page alone. */
async function speed(page) {
  const server = createServer((_, response) => {
    response.writeHead(200, { "content-type": "text/html; charset=utf-8" }).end(page);
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  try {
    return await speedOf(`http://127.0.0.1:${server.address().port}/`);
  } finally {
    server.closeAllConnections();
    server.close();
  }
}

test("a page with nothing to wait for has the whole score and stays in its place", async () => {
  assert.deepEqual(await speed(RIGHT), { score: WHOLE, layout_shift: 0 });
});

test("a page that is busy and moves has less", async () => {
  const found = await speed(SLOW);
  assert.ok(found.score < WHOLE && found.layout_shift > 0, JSON.stringify(found));
});
