// Runs the island of `fields.rs` on a page whose fields a person may have changed before its code came, and prints what
// the page and the island have then.
//
// Usage: node fields.mjs <name of the island in main.js> <untouched | changed>

import { made, show } from "./page.mjs";

const [island, change] = process.argv.slice(2);
const text = made("input", { value: "ann" });
const box = made("input", { type: "checkbox" });
const area = made("textarea", {}, "one");
const small = made("option", { value: "s" }, "S");
const medium = made("option", { value: "m", selected: "" }, "M");
const select = made("select", {}, small, medium);
const red = made("input", { type: "radio", checked: "" });
const blue = made("input", { type: "radio" });
const fixed = made("input", { value: "fixed" });
const form = made("form", { title: "ann false one m red" }, text, box, area, select, red, blue, fixed);
const root = made("rt-island", { "data-i": `./main.js#${island}` }, form);
show(root);

const fields = [text, box, area, select, red, blue, fixed];
const events = [];
fields.forEach((field, index) => {
  for (const name of ["input", "change"]) {
    field.addEventListener(name, () => events.push(`${name} ${index}`));
  }
});

if (change === "changed") {
  text.value = "typed";
  box.checked = true;
  area.value = "two";
  select.value = "s";
  blue.checked = true;
  fixed.value = "other";
}

function tell(when) {
  const color = red.checked ? "red" : blue.checked ? "blue" : "none";
  console.log(`${when} page: ${text.value} ${box.checked} ${area.value} ${select.value} ${color} ${fixed.value}`);
  console.log(`${when} island: ${form.getAttribute("title")}`);
}

const isReady = new Promise((done) => root.addEventListener("rt:ready", done));
await import("./rt.js");
await isReady;
tell("ready");
console.log(`events: ${events.join(", ")}`);

text.value = "later";
text.dispatchEvent(new Event("input", { bubbles: true }));
await new Promise((done) => setTimeout(done));
tell("later");
console.log(`same fields: ${fields.every((field, index) => form.childNodes[index] === field)}`);
