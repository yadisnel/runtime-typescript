// The service worker of a site with `serviceWorker` in its first layout. It keeps the files and the pages that the build
// lists and nothing else: a page comes from the network, and from what the worker has when there is no network. A worker
// whose lists are empty takes itself away, with all that the ones before it had.
import {
  addEventListener,
  type Answer,
  type Asked,
  type AskedHow,
  type Cache,
  caches,
  fetch,
  type Fetching,
  location,
  registration,
  rtSite,
  skipWaiting,
} from "./worker_scope.ts";

/** What the server says of an answer that is of one person. */
const PRIVATE = /\b(?:private|no-store)\b/i;
/**
 * A page is asked for as somebody whom the site does not know. The browser never shows a cookie to a worker, so the server
 * says `private` of an answer with one when the request has this header.
 */
const AS_NOBODY: AskedHow = {
  cache: "no-cache",
  credentials: "omit",
  headers: { "rt-precache": "1" },
  redirect: "manual",
};

/** Two sites below the same origin have workers of their own. */
const OWN = `rt ${registration.scope} `;
const NAME = OWN + rtSite.version;
const isEmpty = rtSite.files.length === 0 && rtSite.pages.length === 0;
const files = new Set<string>(rtSite.files.map(whole));

function whole(url: string): string {
  return new URL(url, location.href).href;
}

function isOfAll(answer: Answer): boolean {
  return answer.ok && !PRIVATE.test(answer.headers.get("cache-control") ?? "");
}

/** Keeps a file. The same name in another version is the same file. */
async function keepFile(cache: Cache, url: string): Promise<void> {
  const answer = await caches.match(url) ?? await fetch(url);
  if (!isOfAll(answer)) {
    throw new Error(`The file ${url} answers with ${answer.status}`);
  }
  await cache.put(url, answer);
}

/** Keeps a page, unless its answer is of one person, a redirection or an error. */
async function keepPage(cache: Cache, url: string): Promise<void> {
  const answer = await fetch(url, AS_NOBODY);
  if (isOfAll(answer)) {
    await cache.put(url, answer);
  }
}

async function install(): Promise<void> {
  if (isEmpty) {
    await skipWaiting();
    return;
  }
  const cache = await caches.open(NAME);
  await Promise.all([
    ...rtSite.files.map((url) => keepFile(cache, url)),
    ...rtSite.pages.map((url) => keepPage(cache, url)),
  ]);
}

async function activate(): Promise<void> {
  const names = await caches.keys();
  const old = names.filter((name) => name.startsWith(OWN) && (isEmpty || name !== NAME));
  await Promise.all(old.map((name) => caches.delete(name)));
  if (isEmpty) {
    await registration.unregister();
  } else if (rtSite.pages.length > 0) {
    await registration.navigationPreload?.enable();
  } else {
    // The worker before this one may have had pages, and nobody takes what the browser would ask for.
    await registration.navigationPreload?.disable();
  }
}

async function file(request: Asked): Promise<Answer> {
  const cache = await caches.open(NAME);
  return await cache.match(request, { ignoreVary: true }) ?? await fetch(request);
}

async function page({ request, preloadResponse }: Fetching): Promise<Answer> {
  try {
    return await preloadResponse ?? await fetch(request);
  } catch (error) {
    const cache = await caches.open(NAME);
    const { origin, pathname } = new URL(request.url);
    const own = await cache.match(origin + pathname, { ignoreVary: true });
    const known = own ?? await cache.match(rtSite.offline, { ignoreVary: true });
    if (known === undefined) {
      throw error;
    }
    return known;
  }
}

addEventListener("install", (event) => {
  event.waitUntil(install());
});
addEventListener("activate", (event) => {
  event.waitUntil(activate());
});
addEventListener("fetch", (event) => {
  const { method, mode, url } = event.request;
  if (method !== "GET") {
    return;
  }
  if (mode === "navigate" && rtSite.pages.length > 0) {
    event.respondWith(page(event));
  } else if (files.has(url)) {
    event.respondWith(file(event.request));
  }
});
