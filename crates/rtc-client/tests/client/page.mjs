// The part of the DOM that the runtime uses, with the rules of HTML for what a field has: its attributes say it until
// someone changes it.

export class Node {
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
    node.parentNode?.removeChild(node);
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

export class Element extends Node {
  namespaceURI = "http://www.w3.org/1999/xhtml";
  /** What someone put in the field; none while its attributes say it. */
  put = { value: null, checked: null, selected: null };
  /** Whether a video has no sound. Its attribute says it only when the page comes with it. */
  muted = false;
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
    } else if (this.getAttribute("type") === "range") {
      this.put.value = String(Math.min(Number(value), Number(this.getAttribute("max") ?? 100)));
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

  set selected(isSelected) {
    if (isSelected && this.parentNode?.localName === "select") {
      this.parentNode.querySelectorAll("option").forEach((option) => (option.put.selected = false));
    }
    this.put.selected = isSelected;
  }
}

/** An element with its attributes and what it has inside. */
export function made(tag, attributes, ...children) {
  const node = new Element(tag);
  Object.entries(attributes).forEach(([name, value]) => node.setAttribute(name, value));
  for (const child of children) {
    node.insertBefore(typeof child === "string" ? new Node(3, child) : child, null);
  }
  return node;
}

/** Makes `root` all that the page has. */
export function show(root) {
  const document = made("html", {}, root);
  document.querySelector = (tags) => document.querySelectorAll(tags)[0] ?? null;
  document.createElement = (tag) => new Element(tag);
  document.createTextNode = (data) => new Node(3, data);
  document.createComment = (data) => new Node(8, data);
  globalThis.document = document;
  // Nothing is ever in sight.
  globalThis.IntersectionObserver = class {
    observe() {}
  };
  globalThis.reportError = (error) => console.log("error", String(error));
}
