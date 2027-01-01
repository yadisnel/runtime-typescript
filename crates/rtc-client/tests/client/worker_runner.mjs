// Runs the service workers of the files of the command line one after the other, as a browser does with the builds of a
// site, against a network and the caches of an origin that are here. Prints what each one does.
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";

const ORIGIN = "https://shop.example";
const site = new Map([
  ["/_a/a.1.css", {}],
  ["/_a/b.2.js", {}],
  ["/", {}],
  ["/about", {}],
  ["/offline", {}],
  ["/account", { control: "private, no-cache" }],
  ["/basket", { control: "no-store" }],
  ["/old", { status: 301 }],
  ["/gone", { status: 404 }],
  ["/news", {}],
]);
const stores = new Map([["of the program", new Map()]]);
let isThereNetwork = true;
let asked = [];

const whole = (url) => new URL(url, `${ORIGIN}/sw.js`).href;
const nameOf = (request) => (typeof request === "string" ? request : request.url);

async function network(request, how = {}) {
  const url = whole(nameOf(request));
  const path = new URL(url).pathname;
  asked.push([path, how.credentials, how.redirect, how.headers?.["rt-precache"]].filter(Boolean).join(" "));
  if (!isThereNetwork) {
    throw new TypeError("no network");
  }
  const { status = 200, control = null } = site.get(path) ?? { status: 404 };
  return { ok: status === 200, status, text: `${path} of the network`, headers: { get: () => control } };
}

function cacheOf(name) {
  const store = stores.get(name) ?? new Map();
  stores.set(name, store);
  return {
    match: async (request) => store.get(whole(nameOf(request))),
    put: async (url, answer) => {
      store.set(whole(url), { ...answer, text: answer.text.replace("network", "cache") });
    },
  };
}

const caches = {
  open: async (name) => cacheOf(name),
  match: async (url) => [...stores.values()].map((store) => store.get(whole(url))).find(Boolean),
  keys: async () => [...stores.keys()],
  delete: async (name) => stores.delete(name),
};

function started(file) {
  const listeners = {};
  const registration = {
    scope: `${ORIGIN}/`,
    navigationPreload: {
      enable: async () => console.log("  preloads"),
      disable: async () => console.log("  does not preload"),
    },
    unregister: async () => console.log("  goes away"),
  };
  runInNewContext(readFileSync(file, "utf8"), {
    addEventListener: (name, listener) => {
      listeners[name] = listener;
    },
    caches,
    fetch: network,
    location: { href: `${ORIGIN}/sw.js` },
    registration,
    skipWaiting: async () => console.log("  does not wait"),
    URL,
  });
  return listeners;
}

async function lasting(listener) {
  let work;
  listener({ waitUntil: (promise) => (work = promise) });
  try {
    await work;
    return true;
  } catch (error) {
    console.log(`  ${error.message}`);
    return false;
  }
}

async function shown(listener, path, { method = "GET", mode = "navigate", preload } = {}) {
  let answer;
  const request = { method, mode, url: ORIGIN + path };
  listener({ request, preloadResponse: Promise.resolve(preload), respondWith: (promise) => (answer = promise) });
  const text = answer === undefined ? "of the browser" : await answer.then((one) => one.text, (error) => error.message);
  console.log(`  ${method} ${path}: ${text}`);
}

for (const file of process.argv.slice(2)) {
  console.log(file.split("/").at(-1));
  isThereNetwork = true;
  asked = [];
  const { install, activate, fetch } = started(file);
  const isInstalled = await lasting(install);
  console.log(`  asks for ${asked.sort().join(", ") || "nothing"}`);
  if (!isInstalled) {
    continue;
  }
  await lasting(activate);
  for (const [name, store] of stores) {
    console.log(`  ${name}: ${[...store.keys()].map((url) => new URL(url).pathname).sort().join(" ")}`);
  }
  await shown(fetch, "/about?from=home");
  await shown(fetch, "/news", { preload: { text: "asked for by the browser" } });
  await shown(fetch, "/_a/a.1.css", { mode: "no-cors" });
  await shown(fetch, "/_a/other.3.png", { mode: "no-cors" });
  await shown(fetch, "/about", { method: "POST" });
  isThereNetwork = false;
  await shown(fetch, "/about?from=home");
  await shown(fetch, "/news");
}
