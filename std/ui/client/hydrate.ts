// Makes the islands of a page interactive (`contracts/client-runtime.md`).
import {
  document,
  type DomElement,
  importModule,
  IntersectionObserver,
  isDevelopment,
  location,
  requestIdleCallback,
} from "./dom.ts";
import { close, type Element, inside, Place, put } from "./elements.ts";
import { fail } from "./failures.ts";
import { keeping, valuesOf } from "./hot.ts";
import { restore, tell, written } from "./kept.ts";
import { Mismatch, onError, own, root, Suspended, untrack } from "./signals.ts";
import { LANGUAGE, say } from "./texts.ts";

export const TAG = "rt-island";
/** The module of an island and its name there. */
export const MODULE = "data-i";
const LOAD = "data-l";
export const PROPS = "data-p";
/** The language of the page and the file with the texts of the island in it. */
export const TEXTS = "data-t";
/** The name that the program gave it. */
const NAME = "data-n";
/** It is interactive. */
export const READY = "data-r";

/** What ends each island: nothing while its module loads. */
const islands = new WeakMap<DomElement, () => void>();

/** An island whose code is at another place under `rt dev`, and where it was since the page has its build. */
interface Moved {
  readonly url: string;
  readonly before: readonly string[];
}

/** Where the code of each island is now, by the place that a page may still say. */
const places = new Map<string, string>();

function placeOf(node: DomElement): string {
  const place = node.getAttribute(MODULE) ?? "";
  return isDevelopment ? places.get(place) ?? place : place;
}

function partsOf(node: DomElement): [file: string, name: string] {
  const [file = "", name = ""] = placeOf(node).split("#");
  return [file, name];
}

function textsOf(node: DomElement): [language: string, file: string] {
  const [language = "", file = ""] = (node.getAttribute(TEXTS) ?? "").split(" ");
  return [language, file];
}

/** The island of the page with the name `id`: the one of its `name` option, or of its component. */
export function claim(id: string): DomElement {
  for (const node of document.querySelectorAll(TAG)) {
    if ((node.getAttribute(NAME) ?? partsOf(node)[1]) === id) {
      return node;
    }
  }
  throw new Error(`The page has no island called "${id}"`);
}

/** Puts in `node` what `render` gives; what ends it. */
function mount(
  node: DomElement,
  render: () => Element,
  isWritten: boolean,
  values = new Map<string, unknown[]>(),
): () => void {
  let end = (): void => {};
  try {
    root((dispose) => {
      end = dispose;
      const island = own();
      [island.key, island.value] = [LANGUAGE, textsOf(node)[0]];
      onError((error) => {
        // What waits without a `Suspense` around has nothing in its place.
        if (!(error instanceof Suspended)) {
          fail(node, error);
        }
      });
      const place = new Place(node, isWritten ? node.firstChild : null, isWritten);
      const show = (): void => put(place, inside(node, render));
      untrack(isDevelopment ? () => keeping(node, values, show) : show);
      close(place);
    });
  } catch (error) {
    end();
    throw error;
  }
  return end;
}

function start(node: DomElement, render: () => Element): () => void {
  const html = isDevelopment ? node.innerHTML : "";
  try {
    const end = mount(node, render, true);
    tell(node);
    return end;
  } catch (error) {
    if (!(error instanceof Mismatch)) {
      throw error;
    }
    node.textContent = "";
    const end = mount(node, render, false);
    if (isDevelopment) {
      const name = partsOf(node)[1];
      console.warn(
        `${error.message}, in the island ${name}, which is rendered again.`,
        { server: html, island: node.innerHTML },
      );
    }
    return end;
  }
}

function propsOf(node: DomElement): unknown {
  return JSON.parse(node.getAttribute(PROPS) ?? "{}");
}

function isReady(node: DomElement): void {
  node.setAttribute(READY, "");
  node.dispatchEvent(new Event("rt:ready", { bubbles: true }));
}

/** Loads the module of `node` and makes it interactive, without waiting for its strategy. */
export async function hydrate(node: DomElement): Promise<void> {
  if (islands.has(node)) {
    return;
  }
  const waits = (): void => {};
  islands.set(node, waits);
  const [file, name] = partsOf(node);
  const said = textsOf(node)[1];
  const loaded = [importModule(file), ...said === "" ? [] : [importModule(said)]];
  const [module, texts] = await Promise.all(loaded);
  const component = module?.[name] as (props: unknown) => Element;
  if (texts !== undefined) {
    say(texts.default as Parameters<typeof say>[0]);
  }
  if (islands.get(node) !== waits) {
    // It was taken out of the page.
    return;
  }
  const props = propsOf(node);
  islands.set(node, start(node, () => component(props)));
  isReady(node);
}

/** Puts the code at `place` in `node`, with what its signals and its fields have. */
async function renew(node: DomElement, place: string): Promise<void> {
  node.setAttribute(MODULE, place);
  const end = islands.get(node);
  if (end === undefined) {
    // It takes its code when its strategy says.
    return;
  }
  if (!node.hasAttribute(READY)) {
    // The code before is on its way, or it failed.
    islands.delete(node);
    await hydrate(node);
    return;
  }
  const [file, name] = partsOf(node);
  const module = await importModule(file);
  if (islands.get(node) !== end || node.getAttribute(MODULE) !== place) {
    // It was taken out of the page, or it has newer code.
    return;
  }
  const component = module[name] as (props: unknown) => Element;
  const values = valuesOf(node);
  const fields = written(node);
  const props = propsOf(node);
  end();
  node.textContent = "";
  islands.set(node, mount(node, () => component(props), false, values));
  restore(node, fields);
  isReady(node);
}

/** Changes the code of the islands of the page that `rt dev` built again. */
export function follow(): void {
  document.addEventListener("rt:hmr", (event) => {
    event.preventDefault();
    const { detail } = event as Event & { readonly detail: readonly Moved[] };
    for (const { url, before } of detail) {
      places.delete(url);
      before.forEach((place) => places.set(place, url));
    }
    const all: Promise<void>[] = [];
    for (const node of document.querySelectorAll(TAG)) {
      const place = places.get(node.getAttribute(MODULE) ?? "");
      if (place !== undefined) {
        all.push(renew(node, place));
      }
    }
    Promise.all(all).catch((error: Error) => {
      console.error(error);
      location.reload();
    });
  });
}

/** Ends the effects of an island. */
export function release(node: DomElement): void {
  const end = islands.get(node);
  islands.delete(node);
  node.removeAttribute(READY);
  end?.();
}

function run(node: DomElement): void {
  hydrate(node).catch((error: Error) => fail(node, error));
}

function whenVisible(node: DomElement): void {
  const observer = new IntersectionObserver((seen) => {
    if (seen.some((one) => one.isIntersecting)) {
      observer.disconnect();
      run(node);
    }
  });
  // The element of the island has no box of its own.
  let hasBox = false;
  for (const child of node.querySelectorAll(":scope > *")) {
    observer.observe(child);
    hasBox = true;
  }
  if (!hasBox) {
    run(node);
  }
}

const TOUCHES = ["pointerdown", "pointerover", "focusin", "touchstart"];

function whenTouched(node: DomElement): void {
  const touched = (): void => {
    TOUCHES.forEach((event) => node.removeEventListener(event, touched));
    run(node);
  };
  TOUCHES.forEach((event) => node.addEventListener(event, touched));
}

/** Runs `begin` when the page is whole. A script that comes with a part of a page runs before the other parts come. */
export function whenWhole(begin: () => void): void {
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", begin);
  } else {
    begin();
  }
}

/** Follows the strategy of each island of `inside`. */
export function scan(inside: DomElement): void {
  for (const node of inside.querySelectorAll(TAG)) {
    const load = node.getAttribute(LOAD);
    if (load === "visible") {
      whenVisible(node);
    } else if (load === "interaction") {
      whenTouched(node);
    } else if (load === "idle" && requestIdleCallback !== undefined) {
      requestIdleCallback(() => {
        // The person may be on another page by then.
        if (node.isConnected) {
          run(node);
        }
      });
    } else {
      run(node);
    }
  }
}
