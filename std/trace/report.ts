// The reporter of the errors that nobody catches (053 `reportTo`). An application whose `rt.toml` has
// `observability.errors.endpoint` imports it without a word.
// @internal

import { observe } from "../web/insights.ts";
import { configureReports, report } from "./calls.ts";
import { countDropped } from "./dropped.ts";
import { badTelemetry } from "./errors.ts";
import { programSetting } from "./native.ts";
import { pairs, pathOf, protocolNow, resourceNow, urlOf } from "./settings.ts";

const ENDPOINT = "observability.errors.endpoint";
const FORMAT = "observability.errors.format";
const LOGS = "/v1/logs";
/** The version of the protocol of Sentry. */
const SENTRY_VERSION = 7;
/** Nanoseconds between two groups of reports. */
const INTERVAL: i64 = 1_000_000_000;

/** Where the envelopes of a project of Sentry go, and the header with its key, by its DSN: `https://key@host/project`. */
export function ofSentry(dsn: URL): { url: URL; headers: Map<string, string> } {
  const at = dsn.pathname.lastIndexOf("/");
  const project = dsn.pathname.slice(at + 1);
  if (dsn.username === "" || project === "") {
    throw badTelemetry(`\`${ENDPOINT}\``, "the DSN of a project of Sentry");
  }
  const key = `Sentry sentry_version=${SENTRY_VERSION}, sentry_client=rt, sentry_key=${dsn.username}`;
  return {
    url: new URL(`${dsn.origin}${dsn.pathname.slice(0, at)}/api/${project}/envelope/`),
    headers: new Map([["x-sentry-auth", key]]),
  };
}

function reportTo(endpoint: string): void {
  const interval = INTERVAL;
  const resource = resourceNow({});
  const url = urlOf(`\`${ENDPOINT}\``, endpoint);
  if (programSetting(FORMAT) === "otlp") {
    // The headers of every signal may have the key of another collector.
    const variable = "OTEL_EXPORTER_OTLP_LOGS_HEADERS";
    configureReports({
      url: new URL(pathOf(url.href, LOGS)),
      encoding: protocolNow("LOGS", undefined),
      interval,
      headers: pairs(variable, programSetting(variable)),
      resource,
    });
  } else {
    configureReports({ ...ofSentry(url), encoding: "sentry", interval, resource });
  }
  observe(report);
  countDropped("reports");
}

const endpoint = programSetting(ENDPOINT);
if (endpoint !== "") {
  reportTo(endpoint);
}
