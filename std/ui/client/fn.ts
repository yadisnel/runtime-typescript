// The server functions in the browser (044 `contracts/wire.md`): `crates/rtc-client/src/unit.rs` writes `query`, `action`
// or `stream` in place of the import of each one.
import { called } from "./called.ts";
import { document, EventSource, location } from "./dom.ts";
import { type Resource, resource } from "./resource.ts";
import { batch, effect, onCleanup, signal, untrack } from "./signals.ts";
import { soft } from "./soft.ts";

/** What makes of a value what JSON has, or the value again; `null` when it is the same. */
type Change = ((value: unknown) => unknown) | null;

/** The longest input that goes in a URL. */
const LONGEST = 2048;
const NO_CONTENT = 204;
const CONFLICT = 409;
const JSON_TYPE = "application/json";
const CSRF = /(?:^|; )__Host-rt-csrf=([^;]*)/;
/** What `x-rt-invalidate` has for every query of the page. */
const PAGE = "page";

/** A function of the server. */
export class ServerFunction<I, O> {
  readonly url: string;
  readonly #write: Change;
  readonly #read: Change;

  constructor(url: string, write: Change, read: Change) {
    this.url = url;
    this.#write = write;
    this.#read = read;
  }

  /** The input as JSON; `undefined` for one that is `undefined`. */
  textOf(input: I): string | undefined {
    return input === undefined
      ? undefined
      : JSON.stringify(this.#write === null ? input : this.#write(input));
  }

  /** The output, or a value of the stream, that `text` has. */
  valueOf$(text: string): O {
    const value: unknown = JSON.parse(text);
    return (this.#read === null ? value : this.#read(value)) as O;
  }

  /** Its URL with the input. */
  urlOf(text: string | undefined): string {
    return text === undefined ? this.url : `${this.url}?i=${encodeURIComponent(text)}`;
  }
}

export class Query<I, O> extends ServerFunction<I, O> {}
export class Action<I, O> extends ServerFunction<I, O> {}
export class Stream<I, O> extends ServerFunction<I, O> {}

export function query(url: string, write: Change, read: Change): Query<unknown, unknown> {
  return new Query(url, write, read);
}

export function action(url: string, write: Change, read: Change): Action<unknown, unknown> {
  return new Action(url, write, read);
}

export function stream(url: string, write: Change, read: Change): Stream<unknown, unknown> {
  return new Stream(url, write, read);
}

/** The queries of the page, by their URL, with what asks for each one again. */
const asked = new Map<string, Set<() => Promise<void>>>();

/** Asks again for the queries that `header` names; ends when they are there. */
function invalidate(header: string | null): Promise<unknown> {
  const names = (header ?? "").split(",").map((name) => name.trim());
  const all: Promise<void>[] = [];
  if (names.includes(PAGE) && soft.router !== null) {
    all.push(soft.router.refresh());
  }
  for (const [url, queries] of asked) {
    if (names.includes(PAGE) || names.includes(url.slice(url.lastIndexOf("/") + 1))) {
      queries.forEach((again) => all.push(again()));
    }
  }
  return Promise.all(all);
}

/** The document of an error. */
interface Document {
  detail?: string;
  code?: string;
  fields?: Record<string, string[]>;
}

/** An error of a function of the server. */
class FnError extends Error {
  override readonly name = "FnError";
  readonly status: number;
  readonly fields: Record<string, string[]> | undefined;

  constructor(known: Document, status: number) {
    super(known.detail ?? `The server answered ${status}`);
    this.status = status;
    this.fields = known.fields;
    if (known.code !== undefined) {
      this.code = known.code;
    }
  }
}

/** What never settles: the page goes to another one. */
function leaving(): Promise<never> {
  return new Promise(() => {});
}

/** What a function gave, and the end of what the page asks for again after it. */
interface Given<O> {
  readonly value: O;
  readonly fresh: Promise<unknown>;
}

async function call<I, O>(of: ServerFunction<I, O>, url: string, options: RequestInit): Promise<
  Given<O>
> {
  const response = await fetch(url, options);
  const { headers, status } = response;
  const fresh = invalidate(headers.get("x-rt-invalidate"));
  const next = headers.get("x-rt-redirect");
  if (next !== null) {
    if (soft.router === null) {
      location.assign(next);
    } else {
      soft.router.go(next);
    }
    return await leaving();
  }
  if (status === CONFLICT && headers.has("x-rt-reload")) {
    location.reload();
    return await leaving();
  }
  if (!response.ok) {
    const isKnown = (headers.get("content-type") ?? "").startsWith("application/problem+json");
    throw new FnError(isKnown ? await response.json() as Document : {}, status);
  }
  const value = status === NO_CONTENT ? undefined as O : of.valueOf$(await response.text());
  return { value, fresh };
}

function posted(input: string | FormData | undefined): RequestInit {
  const token = CSRF.exec(document.cookie)?.[1];
  const headers: [string, string][] = [["accept", JSON_TYPE]];
  if (token !== undefined) {
    headers.push(["x-rt-csrf", token]);
  }
  if (input === undefined) {
    return { method: "POST", headers };
  }
  if (typeof input === "string") {
    headers.push(["content-type", JSON_TYPE]);
  }
  return { method: "POST", headers, body: input };
}

/** Calls an action with its input, or with the fields of a form. */
function send<I, O>(of: Action<I, O>, input: I | FormData): Promise<Given<O>> {
  return call(of, of.url, posted(input instanceof FormData ? input : of.textOf(input)));
}

async function ask<I, O>(of: Query<I, O>, input: I): Promise<O> {
  const text = of.textOf(input);
  const url = of.urlOf(text);
  // The cache of the browser sends the `ETag` of the output that it has.
  const { value } = await (
    url.length > LONGEST
      ? call(of, of.url, posted(text))
      : call(of, url, { headers: [["accept", JSON_TYPE]] })
  );
  return value;
}

export interface ActionState<O> {
  pending: () => boolean;
  error: () => Error | undefined;
  result: () => O | undefined;
}

export type ActionCall<I, O> = [call: (input: I) => Promise<O>, state: ActionState<O>];

export function useAction<I, O>(of: Action<I, O>): ActionCall<I, O> {
  const [count, setCount] = signal(0);
  const [error, setError] = signal<Error | undefined>(undefined);
  const [result, setResult] = signal<{ value: O | undefined }>({ value: undefined });
  const run = async (input: I): Promise<O> => {
    batch(() => {
      setCount((before) => before + 1);
      setError(undefined);
    });
    try {
      const given = send(of, input);
      called(given);
      const { value } = await given;
      setResult({ value });
      return value;
    } catch (thrown) {
      setError(thrown instanceof Error ? thrown : new Error(String(thrown)));
      throw thrown;
    } finally {
      setCount((before) => before - 1);
    }
  };
  return [run, { pending: () => count() > 0, error, result: () => result().value }];
}

export function useActionState<I, O, S>(
  of: Action<I, O>,
  initial: S,
  reduce: (state: S, result: O) => S = (_, result) => result as unknown as S,
): [state: () => S, submit: (input: I | FormData) => Promise<void>, pending: () => boolean] {
  const [state, setState] = signal(initial);
  const [count, setCount] = signal(0);
  /** The end of the submissions before the next one. */
  let queue: Promise<void> = Promise.resolve();
  const submit = async (input: I | FormData): Promise<void> => {
    setCount((before) => before + 1);
    // One that fails ends the ones that wait for it.
    const given = queue.then(() => send(of, input));
    called(given);
    const own = given.then(({ value }) => setState((before) => reduce(before, value)));
    queue = own;
    try {
      await own;
    } catch (error) {
      queue = Promise.resolve();
      throw error;
    } finally {
      setCount((before) => before - 1);
    }
  };
  return [state, submit, () => count() > 0];
}

export function useQuery<I, O>(of: Query<I, O>, input: () => I): Resource<O> {
  const made = resource(input, (value) => ask(of, value));
  const again = made[1].refetch;
  const all = asked.get(of.url) ?? new Set();
  asked.set(of.url, all);
  all.add(again);
  onCleanup(() => all.delete(again));
  return made;
}

export function useStream<I, O>(of: Stream<I, O>, input: () => I): () => O[] {
  const [values, setValues] = signal<O[]>([]);
  const [failure, setFailure] = signal<Error | null>(null);
  effect(() => {
    const source = new EventSource(of.urlOf(of.textOf(input())));
    untrack(() => {
      setValues([]);
      setFailure(null);
    });
    source.addEventListener("message", (event) => {
      const value = of.valueOf$(event.data);
      setValues((before) => [...before, value]);
    });
    source.addEventListener("end", () => source.close());
    source.addEventListener("fail", (event) => {
      source.close();
      const known = JSON.parse(event.data) as Document & { status?: number };
      setFailure(new FnError(known, known.status ?? 0));
    });
    return () => source.close();
  });
  return () => {
    const error = failure();
    if (error !== null) {
      throw error;
    }
    return values();
  };
}
