// Runs the island of `streams.rs` with a server of the test, and prints the page after each step.
//
// Usage: node streams.mjs <name of the island in main.js> <step>…
//
// A step is `value <data>`, an event of the last connection; `lost`, when the browser connects again by itself; `end`;
// or `refused <status> [<header>]`, an answer that is no stream, whose status `fetch` gives too.

import { Element, made, show } from "./page.mjs";

const [island, ...steps] = process.argv.slice(2);
const CONNECTING = 0;
const CLOSED = 2;

const sources = [];
globalThis.EventSource = class extends EventTarget {
  readyState = CONNECTING;

  constructor(url) {
    super();
    sources.push(this);
    console.log(`connection ${sources.length} to ${url}`);
  }

  close() {
    this.readyState = CLOSED;
  }
};

/** What the server gives to `fetch`. */
let answer = () => new Response(null);
globalThis.fetch = async () => answer();
globalThis.location = { reload: () => console.log("the page loads again") };
// The waits of the runtime are long for a test.
const { setTimeout: wait } = globalThis;
globalThis.setTimeout = (done) => wait(done, 1);

const root = made("rt-island", { "data-i": `./main.js#${island}` });
show(root);

function shown(node) {
  if (node.nodeType === 8) {
    return "";
  }
  return node instanceof Element ? node.childNodes.map(shown).join("") : node.data;
}

const turn = () => new Promise((done) => wait(done, 20));

function send(type, data) {
  sources.at(-1).dispatchEvent(Object.assign(new Event(type), { data }));
}

function refuse(status, header) {
  const headers = header === undefined ? {} : { [header]: "1" };
  if (status >= 400) {
    headers["content-type"] = "application/problem+json";
  }
  const body = JSON.stringify({ detail: `no stream, ${status}`, code: "ERR_NO" });
  answer = () => new Response(body, { status, headers });
  sources.at(-1).readyState = CLOSED;
  send("error");
}

const isReady = new Promise((done) => root.addEventListener("rt:ready", done));
await import("./rt.js");
await isReady;
for (const step of steps) {
  const [kind, value = "", header] = step.split(" ");
  if (kind === "value") {
    send("message", value);
  } else if (kind === "refused") {
    refuse(Number(value), header);
  } else {
    send(kind === "lost" ? "error" : kind);
  }
  await turn();
  console.log(shown(root));
}
