// Who sends a request that does not say it.
/** The headers of a request, of `fetch` or of a client. */
interface Named {
  has(name: string): boolean;
  set(name: string, value: string): void;
}

const NAME = "user-agent";
/** There are services, as the API of GitHub, that refuse a request without this header. */
const PROGRAM = "rt";

/** Puts in `headers` who sends them, unless the program says it. */
export function introduce(headers: Named): void {
  if (!headers.has(NAME)) {
    headers.set(NAME, PROGRAM);
  }
}
