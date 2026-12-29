// The span of each request that the server answers (053 FR-004, FR-008), with the names of OpenTelemetry for HTTP. An
// application imports it without a word, unless `observability.traces` is off.

import { HashMap } from "../collections/mod.ts";
import type { Ctx } from "../web/context.ts";
import type { Served } from "../web/served.ts";
import { traced } from "../web/traced.ts";
import { type AttributeValue, extract, rename, type Span, span, tracing } from "./span.ts";
import "./telemetry.ts";

/** The first status that says that the server failed. */
const FAILURE = 500;
/** The ports of the URL that says none. */
const HTTP_PORT = "80";
const HTTPS_PORT = "443";
const HTTPS = "https:";

/** Says of the span what is known when the request has its answer. */
function finish(own: Span, ctx: Ctx, served: Served): void {
  const route = ctx.pattern$;
  if (route !== "") {
    rename(own, `${ctx.method} ${route}`);
    own.setAttribute("http.route", route);
  }
  own.setAttribute("http.response.status_code", served.status);
  if (served.failure !== undefined) {
    own.setAttribute("error.type", served.failure.name);
    own.recordError(served.failure);
  } else if (served.status >= FAILURE) {
    own.setAttribute("error.type", `${served.status}`);
  }
}

/** The query may be secret, and the address says who the client is, so the span has neither. */
async function run(ctx: Ctx, served: Served, work: () => Promise<void>): Promise<void> {
  // Nobody would get the span.
  if (!tracing.isExported) {
    await work();
    return;
  }
  const { method, url } = ctx;
  const port = url.port || (url.protocol === HTTPS ? HTTPS_PORT : HTTP_PORT);
  const parent = extract(ctx.headers);
  await span(
    method,
    async (own) => {
      await work();
      finish(own, ctx, served);
    },
    {
      kind: "server",
      attributes: new HashMap<string, AttributeValue>([
        ["http.request.method", method],
        ["url.path", url.pathname],
        ["url.scheme", url.protocol.slice(0, -1)],
        ["server.address", url.hostname],
        ["server.port", Number(port)],
      ]),
      ...(parent === undefined ? {} : { parent }),
      traceId: ctx.traceId,
      rest: () => served.rest(),
    },
  );
}

traced.run = run;
