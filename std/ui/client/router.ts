// The client router: it goes from a page to another one without loading what both have.
import { underBase } from "../../web/under_base.ts";
import { type Answer, answerOf, type Asked, forget, prefetch } from "./answers.ts";
import {
  document,
  type DomElement,
  history,
  location,
  reportError,
  self,
  sessionStorage,
} from "./dom.ts";
import { fields, type Kinds } from "./fields.ts";
import { type Follow, followed, watch, watchPointer } from "./links.ts";
import { batch, signal } from "./signals.ts";
import { soft } from "./soft.ts";
import { Swap } from "./swap.ts";

/** Where each entry of the history was scrolled to, by its key, in the storage of the tab. */
const PLACES = "rt-scroll:";
/** Nobody sees it, and it takes no place in the page. */
const HIDDEN = "position:fixed;clip-path:inset(50%)";

/** How long the browser may take to leave this page: after a download it never does. */
const LOADING_MILLIS = 10_000;

export interface NavigateOptions {
  replace?: boolean;
  scroll?: boolean;
}

/** What the history keeps of a page of the router. */
interface Entry {
  readonly rt: string;
  /** Whether its page intercepts the one of the address. */
  readonly over?: boolean;
}

/** How a page takes the place of the one before. */
interface Change extends Asked {
  readonly history: "push" | "replace" | "none";
  readonly scroll: "start" | "stay" | "restore";
  readonly transition?: boolean;
}

/** What `routing.base_path` of `rt.toml` says, which the script of the runtime has. */
export const base: string = document.querySelector("script[data-b]")?.getAttribute("data-b") ?? "";

function pathOf({ pathname }: { readonly pathname: string }): string {
  return pathname.slice(base.length) || "/";
}

/** The parameters of the path, which the page has when an island may ask for them. */
function paramsOfPage(): string {
  return document.querySelector("meta[name=rt-params]")?.getAttribute("content") ?? "";
}

const [path, setPath] = signal(pathOf(location));
const [search, setSearch] = signal(location.search);
const [params, setParams] = signal(paramsOfPage());

/** Tells the islands which page there is now. */
function tell(to: URL): void {
  batch(() => {
    setPath(pathOf(to));
    setSearch(to.search);
    setParams(paramsOfPage());
  });
}

/** The entry of the history that is on the screen. */
let entry = "";
/** The address of the page on the screen, without its hash. */
let shown = "";
/** The slot with a page that intercepts another one; empty without it. */
let slot = "";
/** The address of the page beside that slot, or of the one on the screen. */
let under = "";
/** Counts the changes of page: one that starts ends the ones before. */
let turn = 0;
let announcer: DomElement | null = null;
/** The same, for a browser that gives the page no storage. */
const known = new Map<string, string>();

function without(hash: string): string {
  return hash.split("#", 1)[0] ?? "";
}

/** Where the page is scrolled to. */
function placeNow(): string {
  return `${self.scrollX} ${self.scrollY}`;
}

/** Remembers where the page is scrolled to. */
function keep(): void {
  const place = placeNow();
  known.set(entry, place);
  try {
    sessionStorage.setItem(PLACES + entry, place);
  } catch {
    // It is in `known`.
  }
}

/** Where the entry `key` was scrolled to; null when nobody knows. */
function placeOf(key: string): string | null {
  try {
    return known.get(key) ?? sessionStorage.getItem(PLACES + key);
  } catch {
    // The browser does not let the page have a storage.
    return null;
  }
}

/** The element that the hash of `to` names, as it is or decoded. */
function targetOf({ hash }: URL): DomElement | null {
  const name = hash.slice(1);
  try {
    return document.getElementById(name) ?? document.getElementById(decodeURIComponent(name));
  } catch {
    // It is no text that somebody encoded.
    return null;
  }
}

/** The address of the browser. */
function here(): URL {
  return new URL(location.href);
}

/** What the history has of the entry on the screen. */
function stateOf(): Entry | null {
  return history.state as Entry | null;
}

/** Whether the page on the screen is that of its address, and intercepts no other one. */
function isPlain(): boolean {
  return stateOf()?.over !== true;
}

/** Gives the entry on the screen a key, unless it has one; whether it had it. A page that is `loaded` is always that of
 * its address. */
function named(loaded: boolean): boolean {
  const key = stateOf()?.rt;
  entry = key ?? crypto.randomUUID();
  if (loaded || key === undefined) {
    history.replaceState({ rt: entry }, "", location.href);
  }
  return key !== undefined;
}

/** Tells a screen reader which page there is now. */
function announce(): void {
  if (announcer === null) {
    announcer = document.createElement("div");
    announcer.setAttribute("aria-live", "assertive");
    // The policy of the page refuses a `style` attribute that is written, and not one that is set.
    announcer.style.cssText = HIDDEN;
    document.body.insertBefore(announcer, null);
  }
  announcer.textContent = document.title;
}

function scroll(to: URL, how: Change["scroll"]): void {
  if (how === "stay") {
    return;
  }
  const kept = how === "restore" ? placeOf(entry) : null;
  const target = targetOf(to);
  if (kept !== null) {
    const [x = 0, y = 0] = kept.split(" ").map(Number);
    self.scrollTo(x, y);
  } else if (target !== null) {
    target.scrollIntoView();
  } else {
    self.scrollTo(0, 0);
  }
}

/** Goes to `to` as a link without JavaScript does. */
function load(to: URL, how: Change["history"]): void {
  if (how === "none") {
    // The address is there already.
    location.reload();
  } else {
    location[how === "replace" ? how : "assign"](to.href);
  }
}

function enter(to: URL, how: Change["history"], over: boolean): void {
  const isNew = how === "push";
  if (isNew) {
    entry = crypto.randomUUID();
  }
  history[isNew ? "pushState" : "replaceState"]({ rt: entry, over }, "", to.href);
  // It is of each entry, and the browser would scroll before the page is another one.
  history.scrollRestoration = "manual";
}

/** Runs `change` as a transition, when the person takes them and the browser has them. */
async function shownBy(change: () => void, isTransition: boolean): Promise<void> {
  const isStill = self.matchMedia("(prefers-reduced-motion:reduce)").matches;
  if (isTransition && !isStill && document.startViewTransition !== undefined) {
    await document.startViewTransition(change).updateCallbackDone;
  } else {
    change();
  }
}

/** Puts what comes after the first part, until another change starts. */
async function follow(answer: Answer, swap: Swap, isNow: () => boolean): Promise<void> {
  for (let part = await answer.next(); part !== null && isNow(); part = await answer.next()) {
    swap.add(part);
  }
  if (answer.isBroken && isNow()) {
    location.reload();
  }
}

/** Shows the page `to`. */
async function visit(to: URL, change: Change): Promise<void> {
  turn += 1;
  const own = turn;
  const isNow = (): boolean => own === turn;
  // Another site has no page for the router, and an address that works once is not asked for twice.
  const isHere = to.origin === location.origin;
  const answer = isHere ? await answerOf(to, change).catch(() => null) : null;
  if (!isNow()) {
    return;
  }
  if (answer !== null && answer.moved !== "" && new URL(answer.moved).origin === to.origin) {
    // The server sent the browser to another page, which it gave whole.
    const next = change.history === "none" ? "replace" : change.history;
    const moved = new URL(answer.moved);
    // The server never sees the place of the page that the person asked for.
    moved.hash ||= to.hash;
    await visit(moved, { ...change, history: next });
    return;
  }
  const swap = answer === null || answer.mark === "" ? null : new Swap(answer, watch);
  const isReady = await swap?.prepare();
  if (!isNow()) {
    return;
  }
  if (answer === null || swap === null || isReady !== true) {
    load(to, change.history);
    await new Promise((resolve) => setTimeout(resolve, LOADING_MILLIS));
    return;
  }
  if (change.isUpdate === true) {
    // An island that stays is beside what waits, so all of it goes at once.
    await follow(answer, swap, isNow);
    if (isNow()) {
      swap.update(without(to.href) === shown ? "" : slot);
    }
    return;
  }
  enter(to, change.history, answer.over !== "");
  shown = without(to.href);
  const isBeside = answer.over === "1";
  // The page beside the slot is still there.
  const isClosing = slot !== "" && !isBeside && shown === under;
  slot = isBeside ? swap.slot : "";
  under = isBeside ? under : shown;
  await shownBy(
    () => {
      swap.show(!isClosing);
      tell(to);
      scroll(to, isBeside && change.scroll === "start" ? "stay" : change.scroll);
    },
    change.transition === true || answer.hasTransition,
  );
  announce();
  if (isClosing) {
    return;
  }
  const place = placeNow();
  await follow(answer, swap, isNow);
  // What came late may be what was on the screen, if the person has not moved since.
  if (isNow() && change.scroll === "restore" && place === placeNow()) {
    scroll(to, "restore");
  }
}

function clicked(event: Event): void {
  const follow = followed(event as MouseEvent);
  if (follow === null) {
    return;
  }
  if (follow.to.hash !== "" && without(follow.to.href) === shown) {
    // A place of this page is for the browser.
    keep();
    return;
  }
  event.preventDefault();
  go(follow).catch(reportError);
}

async function go(follow: Follow): Promise<void> {
  const { to, replace = false, scroll = true, transition = false } = follow;
  keep();
  const isSame = replace || to.href === location.href;
  await visit(to, {
    history: isSame ? "replace" : "push",
    scroll: scroll ? "start" : "stay",
    transition,
  });
}

function moved(): void {
  // The entry is another one already, and the page is still where it was.
  if (without(location.href) === shown) {
    if (named(false)) {
      scroll(here(), "restore");
    }
    return;
  }
  keep();
  named(false);
  const change = { history: "none", scroll: "restore", isPlain: isPlain() } as const;
  visit(here(), change).catch(reportError);
}

/** Follows the links of the page. */
export function start(): void {
  named(true);
  shown = without(location.href);
  under = shown;
  document.addEventListener("click", clicked);
  self.addEventListener("popstate", moved);
  self.addEventListener("pagehide", () => {
    keep();
    // The browser scrolls a page that it loads again.
    history.scrollRestoration = "auto";
  });
  soft.router = {
    go: (url) => go({ to: new URL(url, location.href) }).catch(reportError),
    refresh: () => refresh().catch(reportError),
  };
  watch(document);
  watchPointer();
}

/** Asks again for the page on the screen, whose islands stay. */
export async function refresh(): Promise<void> {
  forget();
  const change = { history: "none", scroll: "stay", isUpdate: true } as const;
  if (slot !== "") {
    await visit(new URL(under), { ...change, isPlain: true });
  }
  await visit(here(), { ...change, isPlain: isPlain() });
}

export interface Router {
  navigate(href: string, options?: NavigateOptions): Promise<void>;
  back(): void;
  forward(): void;
  refresh(): Promise<void>;
  prefetch(href: string): void;
}

function addressOf(href: string): URL {
  return new URL(base + href, location.href);
}

const router: Router = {
  navigate: (href, options) => go({ ...options, to: addressOf(href) }),
  back: () => history.go(-1),
  forward: () => history.go(1),
  refresh,
  prefetch: (href) => prefetch(addressOf(href)),
};

/** Goes to `url`: one of another site is loaded, as what the router cannot show. */
export async function navigate(url: string, options?: { replace?: boolean }): Promise<void> {
  const to = URL.canParse(url) ? url : underBase(url, base);
  await go({ ...options, to: new URL(to, location.href) });
}

export function useRouter(): Router {
  return router;
}

export function usePathname(): () => string {
  return path;
}

/** The value that `texts` has, by what the compiler says of its type. */
function made<T>(
  texts: () => string,
  kinds: Kinds,
  read: ((value: unknown) => unknown) | null,
): () => T {
  return () => {
    const value = fields(texts(), kinds);
    return (read === null ? value : read(value)) as T;
  };
}

export function useParams<P extends object>(
  kinds: Kinds,
  read: ((value: unknown) => unknown) | null,
): () => P {
  return made(params, kinds, read);
}

export function useSearchParams<Q>(
  kinds: Kinds,
  read: ((value: unknown) => unknown) | null,
): () => Q {
  return made(search, kinds, read);
}
