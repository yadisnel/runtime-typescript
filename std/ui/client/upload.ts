// How much of a form is in the server. `fetch` does not tell it, so a page that asks sends its forms another way.
import { watchCalls } from "./called.ts";
import { type DomElement, XMLHttpRequest } from "./dom.ts";
import { sending } from "./sending.ts";
import { signal } from "./signals.ts";
import { formNow, watch } from "./status.ts";

/** An `i64` is a `bigint` in the browser. */
export interface Progress {
  readonly loaded: bigint;
  readonly total: bigint;
}

const NO_CONTENT = 204;
/** The headers that `fn.ts` reads. */
const HEADERS = ["content-type", "x-rt-invalidate", "x-rt-redirect", "x-rt-reload"];

/** The form that each body is of. */
const forms = new WeakMap<object, DomElement>();
const [all, setAll] = signal<ReadonlyMap<DomElement, Progress>>(new Map());

function tell(body: object, progress: Progress | null): void {
  const form = forms.get(body);
  if (form !== undefined) {
    setAll((before) => {
      const now = new Map(before);
      now.delete(form);
      if (progress !== null) {
        now.set(form, progress);
      }
      return now;
    });
  }
}

function send(url: string, headers: [string, string][], body: FormData): Promise<Response> {
  return new Promise((resolve, reject) => {
    const request = new XMLHttpRequest();
    request.open("POST", url);
    headers.forEach(([name, value]) => request.setRequestHeader(name, value));
    request.upload.addEventListener("progress", ({ loaded, total }) => {
      tell(body, { loaded: BigInt(loaded), total: BigInt(total) });
    });
    request.addEventListener("load", () => {
      const { status, responseText } = request;
      const known = HEADERS.flatMap((name): [string, string][] => {
        const value = request.getResponseHeader(name);
        return value === null ? [] : [[name, value]];
      });
      const text = status === NO_CONTENT ? null : responseText;
      resolve(new Response(text, { status, headers: known }));
    });
    request.addEventListener("error", () => reject(new TypeError("The server does not answer")));
    request.addEventListener("loadend", () => tell(body, null));
    request.send(body);
  });
}

export function uploadProgress(form: () => DomElement | null): () => Progress | null {
  if (sending.form === null) {
    sending.form = send;
    watch();
    watchCalls((_ended, _value, input) => {
      const now = formNow();
      if (input instanceof FormData && now !== null) {
        forms.set(input, now);
      }
    });
  }
  return () => {
    const known = all();
    const own = form();
    return own === null ? null : known.get(own) ?? null;
  };
}
