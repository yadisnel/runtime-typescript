// Makes the islands of a page interactive (`contracts/client-runtime.md`).
import {
  document,
  type DomElement,
  importModule,
  IntersectionObserver,
  isDevelopment,
  requestIdleCallback,
} from "./dom.ts";
import { close, type Element, inside, Place, put } from "./elements.ts";
import { fail } from "./failures.ts";
import { tell } from "./kept.ts";
import { Mismatch, onError, own, root, untrack } from "./signals.ts";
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

function partsOf(node: DomElement): [file: string, name: string] {
  const [file = "", name = ""] = (node.getAttribute(MODULE) ?? "").split("#");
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
function mount(node: DomElement, render: () => Element, isWritten: boolean): () => void {
  let end = (): void => {};
  try {
    root((dispose) => {
      end = dispose;
      const island = own();
      [island.key, island.value] = [LANGUAGE, textsOf(node)[0]];
      onError((error) => fail(node, error));
      const place = new Place(node, isWritten ? node.firstChild : null, isWritten);
      untrack(() => put(place, inside(node, render)));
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
  const props: unknown = JSON.parse(node.getAttribute(PROPS) ?? "{}");
  islands.set(node, start(node, () => component(props)));
  node.setAttribute(READY, "");
  node.dispatchEvent(new Event("rt:ready", { bubbles: true }));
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
      requestIdleCallback(() => run(node));
    } else {
      run(node);
    }
  }
}
