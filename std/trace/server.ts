// The span of each request that the server answers, with the names of OpenTelemetry for HTTP. An
// application imports it without a word, unless `observability.traces` is off.
// @internal

import { HashMap } from "../collections/mod.ts";
import type { Ctx } from "../web/context.ts";
import type { Served } from "../web/served.ts";
import { traced } from "../web/traced.ts";
import { methodAttributes, shownMethod } from "./methods.ts";
import {
  type AttributeValue,
  begun,
  extract,
  fail,
  passedOn,
  rename,
  type Span,
  tracing,
} from "./span.ts";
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
    rename(own, `${shownMethod(ctx.method)} ${route}`);
    own.setAttribute("http.route", route);
  }
  own.setAttribute("http.response.status_code", served.status);
  if (served.failure !== undefined) {
    own.setAttribute("error.type", served.failure.name);
    own.recordError(served.failure);
  } else if (served.status >= FAILURE) {
    own.setAttribute("error.type", `${served.status}`);
    fail(own);
  }
}

/** The query may be secret, and the address says who the client is, so the span has neither. */
function begin(ctx: Ctx, served: Served): (() => void) | undefined {
  const parent = extract(ctx.headers);
  if (!tracing.isExported) {
    // Nobody would get the span, but the trace of whoever asks does not end here.
    return parent === undefined ? undefined : passedOn(parent, () => served.rest());
  }
  const { method, url } = ctx;
  const port = url.port || (url.protocol === HTTPS ? HTTPS_PORT : HTTP_PORT);
  const { own, end } = begun(shownMethod(method), {
    kind: "server",
    attributes: new HashMap<string, AttributeValue>([
      ...methodAttributes(method),
      ["url.path", url.pathname],
      ["url.scheme", url.protocol.slice(0, -1)],
      ["server.address", url.hostname],
      ["server.port", Number(port)],
    ]),
    ...(parent === undefined ? {} : { parent }),
    traceId: ctx.traceId,
    rest: () => served.rest(),
  });
  return () => {
    finish(own, ctx, served);
    end();
  };
}

traced.begin = begin;
