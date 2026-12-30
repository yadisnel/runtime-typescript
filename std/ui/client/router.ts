// The client router (067): it goes from a page to another one without loading what both have.
import { type Answer, answerOf, prefetch } from "./answers.ts";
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
const HIDDEN =
  "position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%);white-space:nowrap";

export interface NavigateOptions {
  replace?: boolean;
  scroll?: boolean;
}

/** What the history keeps of a page of the router. */
interface Entry {
  readonly rt: string;
}

/** How a page takes the place of the one before. */
interface Change {
  readonly history: "push" | "replace" | "none";
  readonly scroll: "start" | "stay" | "restore";
  readonly transition: boolean;
  /** Whether the server is asked again and the islands stay. */
  readonly isUpdate: boolean;
}

/** What `routing.base_path` of `rt.toml` says, which the script of the runtime has. */
export const base: string = document.querySelector("script[data-b]")?.getAttribute("data-b") ?? "";

function pathOf({ pathname }: URL): string {
  return pathname.slice(base.length) || "/";
}

/** The parameters of the path, which the page has when an island may ask for them. */
function paramsOfPage(): string {
  return document.querySelector("meta[name=rt-params]")?.getAttribute("content") ?? "";
}

const [path, setPath] = signal(pathOf(new URL(location.href)));
const [search, setSearch] = signal(new URL(location.href).search);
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
/** Counts the changes of page: one that starts ends the ones before. */
let turn = 0;
let announcer: DomElement | null = null;

function without(hash: string): string {
  return hash.split("#", 1)[0] ?? "";
}

function keep(): void {
  sessionStorage.setItem(PLACES + entry, `${self.scrollX} ${self.scrollY}`);
}

/** Gives the entry on the screen a key, which it has already after the page was loaded again. */
function named(): void {
  const state = history.state as Entry | null;
  entry = state?.rt ?? crypto.randomUUID();
  if (state?.rt === undefined) {
    history.replaceState({ rt: entry }, "", location.href);
  }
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

function targetOf(to: URL): DomElement | null {
  const id = decodeURIComponent(to.hash.slice(1));
  return id === "" ? null : document.getElementById(id);
}

function scroll(to: URL, how: Change["scroll"]): void {
  if (how === "stay") {
    return;
  }
  const kept = how === "restore" ? sessionStorage.getItem(PLACES + entry) : null;
  const target = targetOf(to);
  if (kept !== null) {
    const [x = "0", y = "0"] = kept.split(" ");
    self.scrollTo(Number(x), Number(y));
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
  } else if (how === "replace") {
    location.replace(to.href);
  } else {
    location.assign(to.href);
  }
}

function enter(to: URL, how: Change["history"]): void {
  if (how === "push") {
    entry = crypto.randomUUID();
    history.pushState({ rt: entry }, "", to.href);
  } else if (how === "replace") {
    history.replaceState({ rt: entry }, "", to.href);
  }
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
  const answer = await answerOf(to, change.isUpdate).catch(() => null);
  if (!isNow()) {
    return;
  }
  if (answer !== null && answer.moved !== "" && new URL(answer.moved).origin === to.origin) {
    // The server sent the browser to another page, which it gave whole.
    const next = change.history === "none" ? "replace" : change.history;
    await visit(new URL(answer.moved), { ...change, history: next });
    return;
  }
  const swap = answer === null || answer.mark === "" ? null : new Swap(answer, watch);
  const isReady = swap !== null && await swap.prepare();
  if (!isNow()) {
    return;
  }
  if (answer === null || swap === null || !isReady) {
    load(to, change.history);
    return;
  }
  if (change.isUpdate) {
    // An island that stays is beside what waits, so all of it goes at once.
    await follow(answer, swap, isNow);
    if (isNow()) {
      swap.update();
    }
    return;
  }
  enter(to, change.history);
  shown = without(to.href);
  await shownBy(
    () => {
      swap.show();
      tell(to);
      scroll(to, change.scroll);
    },
    change.transition,
  );
  announce();
  const place = [self.scrollX, self.scrollY];
  await follow(answer, swap, isNow);
  // What came late may be what was on the screen, if the person has not moved since.
  if (
    isNow() && change.scroll === "restore" && place[0] === self.scrollX && place[1] === self.scrollY
  ) {
    scroll(to, "restore");
  }
}

function clicked(event: Event): void {
  const follow = followed(event as MouseEvent);
  if (follow === null) {
    return;
  }
  keep();
  if (follow.to.hash !== "" && without(follow.to.href) === shown) {
    // A place of this page is for the browser.
    return;
  }
  event.preventDefault();
  go(follow).catch(reportError);
}

async function go({ to, replace, scroll, transition }: Follow): Promise<void> {
  const isSame = replace || to.href === location.href;
  await visit(to, {
    history: isSame ? "replace" : "push",
    scroll: scroll ? "start" : "stay",
    transition,
    isUpdate: false,
  });
}

function moved(): void {
  // The entry is another one already, and the page is still where it was.
  if (without(location.href) === shown) {
    const isKnown = (history.state as Entry | null)?.rt !== undefined;
    named();
    if (isKnown) {
      scroll(new URL(location.href), "restore");
    }
    return;
  }
  keep();
  named();
  const change = {
    history: "none",
    scroll: "restore",
    transition: false,
    isUpdate: false,
  } as const;
  visit(new URL(location.href), change).catch(reportError);
}

/** Follows the links of the page. */
export function start(): void {
  named();
  shown = without(location.href);
  document.addEventListener("click", clicked);
  self.addEventListener("popstate", moved);
  self.addEventListener("pagehide", () => {
    keep();
    // The browser scrolls a page that it loads again.
    history.scrollRestoration = "auto";
  });
  soft.router = {
    go: (url) => {
      keep();
      const to = new URL(url, location.href);
      go({ to, replace: false, scroll: true, transition: false }).catch(reportError);
    },
    refresh: () => {
      refresh().catch(reportError);
    },
  };
  watch(document);
  watchPointer();
}

/** Asks again for the page on the screen, whose islands stay. */
export async function refresh(): Promise<void> {
  const change = { history: "none", scroll: "stay", transition: false, isUpdate: true } as const;
  await visit(new URL(location.href), change);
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
  async navigate(href, { replace = false, scroll = true } = {}) {
    keep();
    await go({ to: addressOf(href), replace, scroll, transition: false });
  },
  back: () => history.go(-1),
  forward: () => history.go(1),
  refresh,
  prefetch: (href) => prefetch(addressOf(href)),
};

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
