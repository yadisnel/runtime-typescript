// The check on two small sites: one with every header that the scanner looks for, and one with none.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { createServer as createSecureServer } from "node:https";
import { test } from "node:test";

import { look, wrongIn } from "./check.mjs";

const PAGE = "<!DOCTYPE html><title>Shapes</title><h1>Shapes</h1>";
const COMPLETE = {
  "content-security-policy": "default-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'",
  "referrer-policy": "no-referrer",
  "strict-transport-security": "max-age=31536000",
  "x-content-type-options": "nosniff",
  "x-frame-options": "DENY",
};
const folder = process.env.CERTIFICATE_FOLDER;
const [key, cert] = await Promise.all(["key.pem", "cert.pem"].map((name) => readFile(`${folder}/${name}`)));

async function listening(server) {
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  return server.address().port;
}

/** What the scanner finds in a site whose pages have `headers`, with or without a way from HTTP to HTTPS. */
async function found(headers, moves) {
  const secure = createSecureServer({ key, cert }, (_, response) => {
    response.writeHead(200, { "content-type": "text/html; charset=utf-8", ...headers }).end(PAGE);
  });
  const httpsPort = await listening(secure);
  const plain = createServer(({ url }, response) => {
    const location = `https://127.0.0.1:${httpsPort}${url}`;
    response.writeHead(moves ? 308 : 200, moves ? { location } : { "content-type": "text/html" }).end();
  });
  try {
    return await look(await listening(plain), httpsPort);
  } finally {
    for (const server of [secure, plain]) {
      server.closeAllConnections();
      server.close();
    }
  }
}

test("a site with every header has the best grade", async () => {
  assert.deepEqual(wrongIn(await found(COMPLETE, true)), []);
});

test("a site with none has another grade, and each test that fails is told", async () => {
  const [grade, ...failed] = wrongIn(await found({}, false));
  assert.match(grade, /^[B-F]/);
  const names = failed.map((line) => line.split(":")[0]);
  for (const name of ["content-security-policy", "redirection", "strict-transport-security"]) {
    assert.ok(names.includes(name), names.join(", "));
  }
});
