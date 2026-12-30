// What the server answers to the client router (067 FR-003, FR-004), parsed as it comes.
import { document, type DomElement, navigator, reportError } from "./dom.ts";
import { onScreen } from "./marks.ts";

const ELEMENT = 1;
/** The nonce of the scripts and the styles of an answer, in its policy. */
const NONCE = /\x27nonce-([^\x27]+)\x27/;
/** How long the page of a link waits for its click. */
const FRESH_MILLIS = 30_000;
const MOST_WAITING = 32;
/** The browser has six connections with a server of HTTP/1.1. */
const MOST_AT_ONCE = 3;

/** The part of a page that the router puts in this one: a list of `template` elements. */
export class Answer {
  /** The mark of the layout whose content changes; empty for a page that has to be loaded. */
  readonly mark: string;
  readonly nonce: string;
  /** Another address, when the server sends the browser there. */
  readonly moved: string;
  readonly since: number = Date.now();
  /** Whether the connection ended before the page. */
  isBroken = false;
  readonly #templates: DomElement[] = [];
  #isWhole = false;
  #wake = (): void => {};

  constructor({ headers, redirected, url }: Response) {
    const isHtml = headers.get("content-type")?.startsWith("text/html") === true;
    this.mark = isHtml ? headers.get("rt-segment") ?? "" : "";
    this.nonce = NONCE.exec(headers.get("content-security-policy") ?? "")?.[1] ?? "";
    this.moved = redirected ? url : "";
  }

  /** Reads the page without running anything of it. */
  async read(body: ReadableStream<Uint8Array>): Promise<void> {
    const page = document.implementation.createHTMLDocument("");
    const decoder = new TextDecoder();
    page.write("<body>");
    try {
      for await (const chunk of body) {
        page.write(decoder.decode(chunk, { stream: true }));
        this.#take(page.body, false);
      }
    } catch {
      this.isBroken = true;
    }
    page.close();
    this.#isWhole = true;
    this.#take(page.body, true);
  }

  /** Takes the elements that the parser has ended: those with something behind. */
  #take(body: DomElement, isWhole: boolean): void {
    let node = body.firstChild;
    while (node !== null && (isWhole || node.nextSibling !== null)) {
      const next = node.nextSibling;
      body.removeChild(node);
      if (node.nodeType === ELEMENT) {
        this.#templates.push(node as DomElement);
      }
      node = next;
    }
    this.#wake();
  }

  /** The next `template`; null after the last one. */
  async next(): Promise<DomElement | null> {
    while (this.#templates.length === 0 && !this.#isWhole) {
      const { promise, resolve } = Promise.withResolvers<void>();
      this.#wake = resolve;
      await promise;
    }
    return this.#templates.shift() ?? null;
  }
}

/** The pages that wait for the click of their link, by what the server is asked for. */
const waiting = new Map<string, Promise<Answer>>();
/** What nobody has asked for yet. */
const queue: string[] = [];
let asking = 0;

/** The address of the parts of the page `to` that are not on the screen. */
function addressOf(to: URL): string {
  const { origin, pathname, search } = to;
  const marks = encodeURIComponent([...onScreen().keys()].join(","));
  return `${origin}${pathname}${search}${search === "" ? "?" : "&"}_rt_segments=${marks}`;
}

async function fetched(address: string): Promise<Answer> {
  const response = await fetch(address, { headers: [["accept", "text/html"]] });
  const answer = new Answer(response);
  if (answer.mark === "" || response.body === null) {
    await response.body?.cancel();
  } else {
    answer.read(response.body).catch(reportError);
  }
  return answer;
}

/** The page `to`, which may be here already. */
export async function answerOf(to: URL, isFresh: boolean): Promise<Answer> {
  const address = addressOf(to);
  const known = waiting.get(address);
  waiting.delete(address);
  if (known !== undefined && !isFresh) {
    const answer = await known.catch(() => null);
    if (answer !== null && !answer.isBroken && Date.now() - answer.since < FRESH_MILLIS) {
      return answer;
    }
  }
  return await fetched(address);
}

function next(): void {
  while (asking < MOST_AT_ONCE) {
    const address = queue.shift();
    if (address === undefined) {
      return;
    }
    asking += 1;
    const answer = fetched(address);
    waiting.set(address, answer);
    const ended = (): void => {
      asking -= 1;
      next();
    };
    answer.then(ended, () => {
      waiting.delete(address);
      ended();
    });
  }
}

/** Asks for the page `to` before anybody goes there, unless the connection is a bad one or the person pays for it. */
export function prefetch(to: URL): void {
  const { saveData = false, effectiveType = "" } = navigator.connection ?? {};
  const address = addressOf(to);
  if (saveData || effectiveType.endsWith("2g") || waiting.has(address) || queue.includes(address)) {
    return;
  }
  for (const first of waiting.keys()) {
    if (waiting.size < MOST_WAITING) {
      break;
    }
    waiting.delete(first);
  }
  queue.push(address);
  next();
}
