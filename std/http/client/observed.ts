// The span of each request that `httpClient` sends, with the names of OpenTelemetry for HTTP.
import { inChild } from "../../trace/child.ts";
import { methodAttributes, shownMethod } from "../../trace/methods.ts";
import { carried, current, fail } from "../../trace/span.ts";
import { type Opened, type Outgoing, portOf } from "./exchange.ts";

/** The first status of an error. */
const ERRORS = 400;

/**
 * Sends a request in a span of its own, which goes in its headers, also over the ones that the program gave. The query and
 * the user of the URL may be secret, so the span does not have them.
 */
export async function observed(
  request: Outgoing,
  headers: Headers,
  send: () => Promise<Opened>,
): Promise<Opened> {
  const { method, url } = request;
  return await inChild(
    shownMethod(method),
    "client",
    [
      ...methodAttributes(method),
      ["server.address", url.hostname],
      ["server.port", portOf(url)],
      ["url.full", `${url.origin}${url.pathname}`],
    ],
    async () => {
      for (const [name, value] of carried()) {
        headers.set(name, value);
      }
      const answer = await send();
      const status = Number(answer.status);
      const own = current();
      own?.setAttribute("http.response.status_code", status);
      if (own !== undefined && status >= ERRORS) {
        own.setAttribute("error.type", `${status}`);
        fail(own);
      }
      return answer;
    },
  );
}
