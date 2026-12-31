// The server functions in the browser (`contracts/wire.md`): `crates/rtc-client/src/unit.rs` writes `query`, `action`
// or `stream` in place of the import of each one.
import { called, type Given, never } from "./called.ts";
import { token } from "./csrf.ts";
import { EventSource, location, type Source } from "./dom.ts";
import { leftBy } from "./left.ts";
import { type Resource, resource } from "./resource.ts";
import { sending } from "./sending.ts";
import { batch, effect, onCleanup, signal, untrack } from "./signals.ts";
import { soft } from "./soft.ts";

/** What makes of a value what JSON has, or the value again; `null` when it is the same. */
type Change = ((value: unknown) => unknown) | null;

/** The longest input that goes in a URL. */
const LONGEST = 2048;
const NO_CONTENT = 204;
const CONFLICT = 409;
/** What a proxy answers while the server is not there. */
const AWAY: readonly number[] = [502, 503, 504];
const STREAM_TYPE = "text/event-stream";
/** The `readyState` of an `EventSource` that does not connect again. */
const CLOSED = 2;
/** The milliseconds until a stream whose server is away connects again. */
const PAUSE = 3000;
const JSON_TYPE = "application/json";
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
    return this.read$(JSON.parse(text)) as O;
  }

  read$(value: unknown): unknown {
    return this.#read === null ? value : this.#read(value);
  }

  /** Its URL with the input. */
  urlOf(text: string | undefined): string {
    return text === undefined ? this.url : `${this.url}?i=${encodeURIComponent(text)}`;
  }
}

export class Query<I, O> extends ServerFunction<I, O> {}
export class Action<I, O> extends ServerFunction<I, O> {}

/** What is wrong with a form. The islands have a `HashMap` as a `Map`. */
export interface Refused {
  readonly ok: false;
  readonly fieldErrors: ReadonlyMap<string, readonly string[]>;
  readonly formError?: string | undefined;
  readonly values: ReadonlyMap<string, string>;
}

/** The result of a form as it goes through the network. */
type Told = { ok: true; value?: unknown } | {
  ok: false;
  fieldErrors: [string, string[]][];
  formError?: string;
  values: [string, string][];
};

export class FormAction<I> extends Action<I, unknown> {
  override valueOf$(text: string): unknown {
    const told = JSON.parse(text) as Told;
    if (told.ok) {
      const { value } = told;
      return { ok: true, value: value === undefined ? undefined : this.read$(value) };
    }
    const { fieldErrors, formError, values } = told;
    return { ok: false, fieldErrors: new Map(fieldErrors), formError, values: new Map(values) };
  }
}

export class Stream<I, O> extends ServerFunction<I, O> {}

export function query(url: string, write: Change, read: Change): Query<unknown, unknown> {
  return new Query(url, write, read);
}

export function action(url: string, write: Change, read: Change): Action<unknown, unknown> {
  return new Action(url, write, read);
}

export function formAction(url: string, write: Change, read: Change): FormAction<unknown> {
  return new FormAction(url, write, read);
}

export function stream(url: string, write: Change, read: Change): Stream<unknown, unknown> {
  return new Stream(url, write, read);
}

/** The states of `useActionState`, by the URL of their action, with what each one does with a call of a `Form`. */
const states = new Map<string, Set<(given: Promise<Given<unknown>>) => void>>();

/** The queries of the page, by their URL, with what asks for each one again. */
const asked = new Map<string, Set<() => Promise<void>>>();

/** Adds `one` to those of `url` while the component is there. */
function added<T>(to: Map<string, Set<T>>, url: string, one: T): void {
  const all = to.get(url) ?? new Set();
  to.set(url, all);
  all.add(one);
  onCleanup(() => all.delete(one));
}

/** Goes to `next`, if there is one, and asks again for the queries that `header` names; ends when they are there. */
function follow(header: string | null, next: string | null): Promise<unknown> {
  const names = (header ?? "").split(",").map((name) => name.trim());
  const { router } = soft;
  const isPage = names.includes(PAGE);
  const all: Promise<void>[] = [];
  if (next === null) {
    if (isPage && router !== null) {
      all.push(router.refresh());
    }
  } else if (router === null) {
    location.assign(next);
    all.push(never());
  } else {
    // The next page does not bring the layouts that are on the screen.
    all.push(router.go(next).then(() => isPage ? router.refresh() : undefined));
  }
  for (const [url, queries] of asked) {
    if (isPage || names.includes(url.slice(url.lastIndexOf("/") + 1))) {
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
export class FnError extends Error {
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

/** Throws the error that `response` has. Gives whether the page loads again, for the server has no such function. */
async function isOld(response: Response): Promise<boolean> {
  const { headers, status } = response;
  if (status === CONFLICT && headers.has("x-rt-reload")) {
    location.reload();
    return true;
  }
  if (!response.ok) {
    const isKnown = (headers.get("content-type") ?? "").startsWith("application/problem+json");
    throw new FnError(isKnown ? await response.json() as Document : {}, status);
  }
  return false;
}

async function call<I, O>(of: ServerFunction<I, O>, url: string, options: RequestInit): Promise<
  Given<O>
> {
  const { body, headers: own = [] } = options;
  const response = await (
    body instanceof FormData && sending.form !== null
      ? sending.form(url, own as [string, string][], body)
      : fetch(url, options)
  );
  const { headers, status } = response;
  const next = headers.get("x-rt-redirect");
  const fresh = follow(headers.get("x-rt-invalidate"), next);
  if (next !== null) {
    return { value: undefined as O, fresh, isGone: true };
  }
  if (await isOld(response)) {
    return { value: undefined as O, fresh: never(), isGone: true };
  }
  const value = status === NO_CONTENT ? undefined as O : of.valueOf$(await response.text());
  return { value, fresh, isGone: false };
}

function posted(input: string | FormData | undefined): RequestInit {
  const headers: [string, string][] = [["accept", JSON_TYPE], ["x-rt-csrf", token()]];
  if (input === undefined) {
    return { method: "POST", headers };
  }
  if (typeof input === "string") {
    headers.push(["content-type", JSON_TYPE]);
  }
  return { method: "POST", headers, body: input };
}

/** Calls an action with its input, or with the fields of a form. */
async function send<I, O>(of: Action<I, O>, input: I | FormData): Promise<Given<O>> {
  return await call(of, of.url, posted(input instanceof FormData ? input : of.textOf(input)));
}

/** Sends the fields of a `Form`: every state of its action has the result, as when the browser sends the form. */
export function sendForm(of: Action<unknown, unknown>, data: FormData): Promise<Given<unknown>> {
  const given = send(of, data);
  called(given, data);
  states.get(of.url)?.forEach((take) => take(given));
  return given;
}

async function ask<I, O>(of: Query<I, O>, input: I): Promise<O> {
  const text = of.textOf(input);
  const url = of.urlOf(text);
  // The cache of the browser sends the `ETag` of the output that it has.
  const { value, isGone } = await (
    url.length > LONGEST
      ? call(of, of.url, posted(text))
      : call(of, url, { headers: [["accept", JSON_TYPE]] })
  );
  return isGone ? await never() : value;
}

/** Gives `take` the value of a call, and then runs `end`. For who called, one that goes to another page never ends. */
async function settled<O>(
  given: Promise<Given<O>>,
  take: (value: O) => void,
  end: () => void,
): Promise<O> {
  try {
    const { value, fresh, isGone } = await given;
    if (!isGone) {
      take(value);
      return value;
    }
    await fresh;
  } finally {
    end();
  }
  return await never();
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
    const given = send(of, input);
    called(given, input);
    try {
      return await settled(
        given,
        (value) => setResult({ value }),
        () => setCount((before) => before - 1),
      );
    } catch (thrown) {
      setError(thrown instanceof Error ? thrown : new Error(String(thrown)));
      throw thrown;
    }
  };
  return [run, { pending: () => count() > 0, error, result: () => result().value }];
}

export function useActionState<I, O, S>(
  of: Action<I, O>,
  initial: S,
  reduce: (state: S, result: O) => S = (_, result) => result as unknown as S,
): [state: () => S, submit: (input: I | FormData) => Promise<void>, pending: () => boolean] {
  // What the action left when the browser sent the form without this code.
  const left = leftBy(of.url);
  const [state, setState] = signal(
    left === null ? initial : reduce(initial, of.valueOf$(left.text)),
  );
  const [count, setCount] = signal(0);
  /** The submissions that go one after another, with the end of the last one. */
  let line = { end: Promise.resolve() };
  const take = (given: Promise<Given<O>>): Promise<O> =>
    settled(
      given,
      (value) => setState((before) => reduce(before, value)),
      () => setCount((before) => before - 1),
    );
  // The `Form` has the error.
  added(states, of.url, (given) => {
    setCount((before) => before + 1);
    take(given as Promise<Given<O>>).catch(() => {});
  });
  const submit = async (input: I | FormData): Promise<void> => {
    setCount((before) => before + 1);
    const own = line;
    // One that fails ends the ones that wait for it.
    const given = own.end.then(() => send(of, input));
    called(given, input);
    own.end = given.then(async ({ fresh, isGone }) => {
      if (isGone) {
        await fresh;
      }
    });
    own.end.catch(() => {});
    try {
      await take(given);
    } catch (error) {
      // The next ones are in another line, which the ones that wait in this one leave as it is.
      if (line === own) {
        line = { end: Promise.resolve() };
      }
      throw error;
    }
  };
  return [state, submit, () => count() > 0];
}

export function useQuery<I, O>(of: Query<I, O>, input: () => I): Resource<O> {
  const made = resource(input, (value) => ask(of, value));
  added(asked, of.url, made[1].refetch);
  return made;
}

export function useStream<I, O>(of: Stream<I, O>, input: () => I): () => O[] {
  const [values, setValues] = signal<O[]>([]);
  const [failure, setFailure] = signal<Error | null>(null);
  effect(() => {
    const url = of.urlOf(of.textOf(input()));
    const left = new AbortController();
    let source: Source;
    untrack(() => {
      setValues([]);
      setFailure(null);
    });
    const open = (): void => {
      if (left.signal.aborted) {
        return;
      }
      source = new EventSource(url);
      source.addEventListener("message", ({ data }) => {
        const value = data === "" ? undefined as O : of.valueOf$(data);
        setValues((before) => [...before, value]);
      });
      source.addEventListener("end", () => source.close());
      source.addEventListener("fail", ({ data }) => {
        source.close();
        const known = JSON.parse(data) as Document & { status?: number };
        setFailure(new FnError(known, known.status ?? 0));
      });
      source.addEventListener("error", () => {
        if (source.readyState === CLOSED) {
          refused().catch(setFailure);
        }
      });
    };
    /** `EventSource` does not say what the server answered in place of a stream, so it is asked again. */
    const refused = async (): Promise<void> => {
      const { signal } = left;
      const response = await fetch(url, { headers: [["accept", STREAM_TYPE]], signal }).catch(() =>
        null);
      if (signal.aborted) {
        return;
      }
      if (response !== null && !AWAY.includes(response.status) && await isOld(response)) {
        return;
      }
      response?.body?.cancel().catch(() => {});
      setTimeout(open, PAUSE);
    };
    open();
    return () => {
      left.abort();
      source.close();
    };
  });
  return () => {
    const error = failure();
    if (error !== null) {
      throw error;
    }
    return values();
  };
}
