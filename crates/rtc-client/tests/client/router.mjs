// Runs the client router in a page with links, against a server and a clock that are here. Prints what it asks for and
// what the page shows.
//
// Usage: node router.mjs <step>…
//
// The server sends `/old` to `/new`. A step is `hover <path>` or `click <path>`, on the link that goes there, `pass <milliseconds>`, or
// `sleep <milliseconds>`, the time of a machine that sleeps: its clock goes on and its timers do not.

import { Element, Node } from "./page.mjs";

const SITE = "https://site.example";
const TOKENS = /<!--(.*?)-->|<\/[\w-]+>|<([\w-]+)([^>]*)>|[^<]+/g;
const FRAGMENT = 11;

/** An element with what the router asks of it besides what the islands do. */
class Tag extends Element {
  style = {};
  content = this.localName === "template" ? fragment() : undefined;

  get id() {
    return this.getAttribute("id") ?? "";
  }

  get children() {
    return this.childNodes.filter((child) => child instanceof Tag);
  }

  insertBefore(node, next) {
    const all = node.nodeType === FRAGMENT ? [...node.childNodes] : [node];
    all.forEach((one) => super.insertBefore(one, next));
    return node;
  }

  matches(selectors) {
    return selectors.split(",").some((selector) => {
      const [tag] = /^[\w-]*/.exec(selector);
      const attributes = [...selector.matchAll(/\[([\w-]+)(?:(\^?=)([^\]]*))?\]/g)];
      return (tag === "" || tag === this.localName) && attributes.every(([, name, how, wanted]) => {
        const value = this.getAttribute(name);
        return value !== null && (how === undefined || (how === "=" ? value === wanted : value.startsWith(wanted)));
      });
    });
  }

  closest(selectors) {
    return this.matches(selectors) ? this : this.parentNode?.closest(selectors) ?? null;
  }

  querySelectorAll(selectors) {
    return this.children.flatMap((child) => [
      ...(child.matches(selectors) ? [child] : []),
      ...child.querySelectorAll(selectors),
    ]);
  }

  querySelector(selectors) {
    return this.querySelectorAll(selectors)[0] ?? null;
  }
}

function fragment() {
  const made = new Tag("");
  made.nodeType = FRAGMENT;
  return made;
}

/** Puts in `to` the nodes of `html`, which has an end for each element. */
function parse(html, to) {
  const open = [to];
  for (const [token, comment, tag, attributes] of html.matchAll(TOKENS)) {
    const parent = open.at(-1);
    if (token.startsWith("</")) {
      open.pop();
    } else if (comment !== undefined) {
      parent.insertBefore(new Node(8, comment), null);
    } else if (tag === undefined) {
      parent.insertBefore(new Node(3, token), null);
    } else {
      const node = new Tag(tag);
      for (const [, name, value] of attributes.matchAll(/([\w-]+)="([^"]*)"/g)) {
        node.setAttribute(name, value);
      }
      parent.insertBefore(node, null);
      open.push(node.content ?? node);
    }
  }
}

function shown(node) {
  if (!(node instanceof Tag)) {
    return node.nodeType === 8 ? `<!--${node.data}-->` : node.data;
  }
  const { localName } = node;
  const written = node.attributes.map(({ name, value }) => ` ${name}="${value}"`).join("");
  return `<${localName}${written}>${(node.content ?? node).childNodes.map(shown).join("")}</${localName}>`;
}

/** A page for the router: its head, its part and what comes late. */
const answerOf = (main, late = "") =>
  `<template></template><template><!--rt-s:root--><main>${main}</main><!--/rt-s:root--></template>${late}`;

const TEMPLATES = `<template id="summary">short</template><template id="s1-note">note</template>`;
let asked = 0;

function serverOf(path) {
  return path === "/late"
    ? answerOf(
      `${TEMPLATES}<template id="s1"></template>wait<!--/s1-->`,
      `<template id="t1"><p>came</p></template>`,
    )
    : answerOf(`${path} of request ${asked}`);
}

let now = 0;
let timers = [];

/** Runs the timers whose time has come, the first ones before. */
function ring() {
  const due = timers.filter(({ at }) => at <= now).sort((one, other) => one.at - other.at);
  timers = timers.filter(({ at }) => at > now);
  due.forEach(({ run }) => run());
}

const body = new Tag("body");
const links = ["/a", "/b", "/late", "/old?q=a%20b#part"].map((path) => `<a href="${path}" data-rt-link="hover">${path}</a>`).join("");
parse(`<nav>${links}</nav><!--rt-s:root--><main>home</main><!--/rt-s:root-->`, body);

const page = new Tag("html");
page.head = new Tag("head");
page.body = body;
page.insertBefore(page.head, null);
page.insertBefore(body, null);

function commentsOf(node) {
  return node.childNodes.flatMap((child) => (child.nodeType === 8 ? [child] : commentsOf(child)));
}

Object.assign(page, {
  readyState: "complete",
  title: "",
  getElementById: () => null,
  createElement: (tag) => new Tag(tag),
  createDocumentFragment: fragment,
  createTreeWalker(root) {
    const all = commentsOf(root);
    return { nextNode: () => all.shift() ?? null };
  },
  implementation: {
    createHTMLDocument() {
      const other = new Tag("body");
      return { body: other, write: (html) => html !== "<body>" && parse(html, other), close() {} };
    },
  },
});

let address = new URL(SITE);
const goTo = (state, _, url) => {
  history.state = state;
  address = new URL(url);
};
const own = {
  document: page,
  location: {
    get href() {
      return address.href;
    },
    origin: SITE,
    get pathname() {
      return address.pathname;
    },
    get search() {
      return address.search;
    },
    assign: (url) => console.log(`loads ${url}`),
    reload: () => console.log("loads the page again"),
  },
  history: { state: null, pushState: goTo, replaceState: goTo },
  self: { scrollX: 0, scrollY: 0, scrollTo() {}, addEventListener() {}, matchMedia: () => ({ matches: false }) },
  sessionStorage: { getItem: () => null, setItem() {} },
  // Nothing is ever in sight.
  IntersectionObserver: class {
    observe() {}
  },
  reportError: (error) => console.log("error", error),
  setTimeout: (run, millis) => void timers.push({ at: now + millis, run }),
  fetch: async (url) => {
    const { pathname } = new URL(url);
    asked += 1;
    console.log(`asks for ${pathname}`);
    const answer = new Response(serverOf(pathname), { headers: { "rt-segment": "root" } });
    const isMoved = pathname === "/old";
    return Object.defineProperties(answer, {
      redirected: { value: isMoved },
      // The server leaves out what the router says in the query.
      url: { value: isMoved ? url.replace("/old", "/new").replace(/._rt_segments=[^&]*/, "") : url },
    });
  },
};
for (const [name, value] of Object.entries(own)) {
  Object.defineProperty(globalThis, name, { value, configurable: true, writable: true });
}
Date.now = () => now;

/** Waits until nothing is on its way: what is here answers without timers. */
async function settled() {
  for (let turn = 0; turn < 20; turn += 1) {
    await new Promise((done) => setImmediate(done));
  }
}

const EVENTS = { hover: "pointerover", click: "click" };

await import("./rt.js");
for (const step of process.argv.slice(2)) {
  const [kind, value] = step.split(" ");
  if (kind in EVENTS) {
    const event = new Event(EVENTS[kind], { bubbles: true, cancelable: true });
    page.querySelector(`a[href=${value}]`).dispatchEvent(Object.assign(event, { button: 0 }));
  } else {
    now += Number(value);
    if (kind === "pass") {
      ring();
    }
  }
  await settled();
  if (kind === "click") {
    console.log(page.querySelector("main").childNodes.map(shown).join(""));
    if (address.search !== "") {
      console.log(`at ${address.href}`);
    }
  }
}
