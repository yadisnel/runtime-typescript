// Runs the island of `life.rs`, and prints the page before and after each step.
//
// Usage: node life.mjs <name of the island in main.js> <new | written | gone> <step>…
//
// The page of a `written` island has what the server wrote. One that is `gone` leaves the page before the browser is idle,
// which it waits for. A step is `click <n>`, the button with that place, or
// `type <text>`, what a person writes in the first `textarea`, or `choose <value>`, in the first `select`.

import { Element, made, Node, show } from "./page.mjs";

const [island, start, ...steps] = process.argv.slice(2);
const mark = (data) => new Node(8, data);

/** What the server writes for a component with a text inside a `Suspense`: each one is between its marks. */
function written() {
  const user = [mark("["), made("p", {}, mark("["), "ann", mark("]")), mark("]")];
  return [made("div", {}, mark("["), mark("["), ...user, mark("]"), mark("["), mark("]"), mark("]"))];
}

const root = made("rt-island", { "data-i": `./main.js#${island}` }, ...(start === "written" ? written() : []));
show(root);
// The console has what the island says of a page that is not the one of the server.
console.warn = () => {};

function shown(node) {
  if (node.nodeType === 8) {
    return "";
  }
  if (!(node instanceof Element)) {
    return node.data;
  }
  const { localName } = node;
  if (localName === "textarea" || localName === "input" || localName === "select") {
    return `<${localName}=${node.value}>`;
  }
  const inside = node.childNodes.map(shown).join("");
  return localName === "video" ? `<video ${node.muted ? "muted" : "loud"}>` : `<${localName}>${inside}</>`;
}

const turn = () => new Promise((done) => setTimeout(done, 20));
const first = root.childNodes[0];
const tell = () => console.log(root.childNodes.map(shown).join(""));

if (start === "gone") {
  root.setAttribute("data-l", "idle");
  root.isConnected = false;
  globalThis.requestIdleCallback = (run) => setTimeout(run);
  await import("./rt.js");
  await turn();
  tell();
  process.exit();
}

const isReady = new Promise((done) => root.addEventListener("rt:ready", done));
await import("./rt.js");
await isReady;
tell();
await turn();
tell();
for (const step of steps) {
  const [kind, value] = step.split(" ");
  if (kind === "click") {
    root.querySelectorAll("button")[Number(value)].dispatchEvent(new Event("click", { bubbles: true }));
  } else {
    const field = root.querySelectorAll(kind === "type" ? "textarea" : "select")[0];
    field.value = value;
    field.dispatchEvent(new Event("input", { bubbles: true }));
    field.dispatchEvent(new Event("change", { bubbles: true }));
  }
  await turn();
  tell();
}
if (start === "written") {
  console.log(`same page: ${root.childNodes[0] === first}`);
}
