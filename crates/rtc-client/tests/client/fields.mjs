// Runs the island of `fields.rs` on a page whose fields a person may have changed before its code came, and prints what
// the page and the island have then. The page is the part of the DOM that the runtime uses, with the rules of HTML for
// what a field has: its attributes say it until someone changes it.
//
// Usage: node fields.mjs <name of the island in main.js> <untouched | changed>

class Node {
  parentNode = null;
  childNodes = [];
  #listeners = new Map();

  constructor(nodeType, data) {
    this.nodeType = nodeType;
    this.data = data;
  }

  get firstChild() {
    return this.childNodes[0] ?? null;
  }

  get nextSibling() {
    const all = this.parentNode.childNodes;
    return all[all.indexOf(this) + 1] ?? null;
  }

  get textContent() {
    return this.data ?? this.childNodes.map((child) => child.textContent).join("");
  }

  set textContent(text) {
    this.childNodes = [];
    if (text !== "") {
      this.insertBefore(new Node(3, text), null);
    }
  }

  insertBefore(node, next) {
    node.parentNode = this;
    this.childNodes.splice(next === null ? this.childNodes.length : this.childNodes.indexOf(next), 0, node);
    return node;
  }

  removeChild(node) {
    this.childNodes.splice(this.childNodes.indexOf(node), 1);
    node.parentNode = null;
    return node;
  }

  addEventListener(name, listener) {
    this.#listeners.set(name, [...(this.#listeners.get(name) ?? []), listener]);
  }

  removeEventListener(name, listener) {
    this.#listeners.set(name, (this.#listeners.get(name) ?? []).filter((one) => one !== listener));
  }

  dispatchEvent(event) {
    Object.defineProperty(event, "target", { value: this });
    for (let node = this; node !== null; node = event.bubbles ? node.parentNode : null) {
      Object.defineProperty(event, "currentTarget", { value: node, configurable: true });
      for (const listener of node.#listeners.get(event.type) ?? []) {
        listener.call(node, event);
      }
    }
    return true;
  }
}

class Element extends Node {
  namespaceURI = "http://www.w3.org/1999/xhtml";
  /** What someone put in the field; none while its attributes say it. */
  put = { value: null, checked: null, selected: null };
  #attributes = new Map();

  constructor(localName) {
    super(1);
    this.localName = localName;
  }

  get attributes() {
    return [...this.#attributes].map(([name, value]) => ({ name, value }));
  }

  getAttribute(name) {
    return this.#attributes.get(name) ?? null;
  }

  hasAttribute(name) {
    return this.#attributes.has(name);
  }

  setAttribute(name, value) {
    this.#attributes.set(name, value);
  }

  removeAttribute(name) {
    this.#attributes.delete(name);
  }

  get innerHTML() {
    return this.textContent;
  }

  querySelectorAll(tags) {
    const wanted = tags.split(",");
    const inside = this.childNodes.filter((child) => child instanceof Element);
    return inside.flatMap((child) => [
      ...(wanted.includes(child.localName) ? [child] : []),
      ...child.querySelectorAll(tags),
    ]);
  }

  cloneNode() {
    const made = new Element(this.localName);
    this.attributes.forEach(({ name, value }) => made.setAttribute(name, value));
    // The copy of a field has what someone put in it, and the one of an option does not.
    made.put = { ...this.put, selected: null };
    for (const child of this.childNodes) {
      made.insertBefore(child instanceof Element ? child.cloneNode() : new Node(child.nodeType, child.data), null);
    }
    return made;
  }

  get value() {
    if (this.localName === "select") {
      return this.querySelectorAll("option").find((option) => option.selected)?.value ?? "";
    }
    const isTicked = ["checkbox", "radio"].includes(this.getAttribute("type"));
    const written = this.localName === "textarea" ? this.textContent : this.getAttribute("value");
    return this.put.value ?? written ?? (isTicked ? "on" : "");
  }

  set value(value) {
    if (this.localName === "select") {
      this.querySelectorAll("option").forEach((option) => (option.put.selected = option.value === value));
    } else {
      this.put.value = value;
    }
  }

  get checked() {
    return this.put.checked ?? this.hasAttribute("checked");
  }

  set checked(isChecked) {
    if (isChecked && this.getAttribute("type") === "radio") {
      const group = this.parentNode.querySelectorAll("input").filter((one) => one.getAttribute("type") === "radio");
      group.forEach((one) => (one.put.checked = false));
    }
    this.put.checked = isChecked;
  }

  get selected() {
    return this.put.selected ?? this.hasAttribute("selected");
  }
}

function made(tag, attributes, ...children) {
  const node = new Element(tag);
  Object.entries(attributes).forEach(([name, value]) => node.setAttribute(name, value));
  for (const child of children) {
    node.insertBefore(typeof child === "string" ? new Node(3, child) : child, null);
  }
  return node;
}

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
const document = made("html", {}, root);
document.createElement = (tag) => new Element(tag);
document.createTextNode = (data) => new Node(3, data);
document.createComment = (data) => new Node(8, data);
globalThis.document = document;
globalThis.reportError = (error) => console.log("error", String(error));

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

function show(when) {
  const color = red.checked ? "red" : blue.checked ? "blue" : "none";
  console.log(`${when} page: ${text.value} ${box.checked} ${area.value} ${select.value} ${color} ${fixed.value}`);
  console.log(`${when} island: ${form.getAttribute("title")}`);
}

const isReady = new Promise((done) => root.addEventListener("rt:ready", done));
await import("./rt.js");
await isReady;
show("ready");
console.log(`events: ${events.join(", ")}`);

text.value = "later";
text.dispatchEvent(new Event("input", { bubbles: true }));
await new Promise((done) => setTimeout(done));
show("later");
console.log(`same fields: ${fields.every((field, index) => form.childNodes[index] === field)}`);
