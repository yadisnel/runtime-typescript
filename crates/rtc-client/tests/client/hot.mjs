// Runs an island, changes what its signals and its fields have, and puts other code in its place as `rt dev` does. Prints
// what the page shows each time.
//
// Usage: node hot.mjs <a place of the code>...

import { made, show } from "./page.mjs";

const places = process.argv.slice(2);
const root = made("rt-island", { "data-i": places[0] });
// Nobody touches this one, so its code is not loaded.
const later = made("rt-island", { "data-i": places[0], "data-l": "interaction" });
show(made("body", {}, root, later));
globalThis.location = { pathname: "/", search: "", reload: () => console.log("reload") };

/** The page as text, with the property of each field. */
function shown(node) {
  if (node.nodeType !== 1) {
    return node.nodeType === 3 ? node.data : "";
  }
  const value = node.localName === "input" ? `=${node.value}` : "";
  return `<${node.localName}${value}>${node.childNodes.map(shown).join("")}</>`;
}

const settled = () => new Promise((done) => setTimeout(done, 20));

function click(at) {
  root.querySelectorAll("button")[at]?.dispatchEvent(new Event("click", { bubbles: true }));
}

function change(url, before) {
  const event = new CustomEvent("rt:hmr", { detail: [{ url, before }], cancelable: true });
  document.dispatchEvent(event);
  return event.defaultPrevented;
}

await import("./rt.js");
await settled();
console.log(shown(root));
for (const at of [0, 0, 1, 2, 2, 2, 3]) {
  click(at);
}
root.querySelectorAll("input")[0].value = "typed";
await settled();
console.log(shown(root));
for (let at = 1; at < places.length; at += 1) {
  const isTaken = change(places[at], places.slice(0, at));
  await settled();
  const areThere = [root, later].every((one) => one.getAttribute("data-i") === places[at]);
  console.log(isTaken, areThere, root.hasAttribute("data-r"), later.hasAttribute("data-r"));
  console.log(shown(root));
}
click(0);
await settled();
console.log(shown(root));
