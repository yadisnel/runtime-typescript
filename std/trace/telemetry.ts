// `configureTelemetry` (053). A variable of the environment goes before an option, and an option before the table
// `telemetry` of `rt.toml`, as in `rt:log`.

import type { HashMap } from "../collections/mod.ts";
import { Duration } from "../time/duration.ts";
import { configure, send } from "./calls.ts";
import { countDropped } from "./dropped.ts";
import { badTelemetry } from "./errors.ts";
import { programSetting } from "./native.ts";
import { check, type Sampler } from "./sampler.ts";
import { tracing } from "./span.ts";

type Protocol = "http/protobuf" | "http/json";

interface TelemetryOptions {
  serviceName?: string;
  otlpEndpoint?: string;
  protocol?: Protocol;
  sampler?: Sampler;
  resource?: HashMap<string, string>;
  exportInterval?: Duration;
}

const NAME = "service.name";
const UNKNOWN = "unknown_service";
const PATH = "/v1/traces";
const PROTOCOLS = "`http/protobuf` or `http/json`";
/** The defaults of OpenTelemetry. */
const INTERVAL: i64 = 5_000_000_000;
const NANOS_PER_MILLI: i64 = 1_000_000;
const NANOS_PER_MICRO: i64 = 1_000;

/** A variable of the exporter: the one of the traces goes before the one of every signal. */
function exporterVariable(name: string): string {
  return programSetting(`OTEL_EXPORTER_OTLP_TRACES_${name}`) ||
    programSetting(`OTEL_EXPORTER_OTLP_${name}`);
}

function protocolOf(name: string, text: string): Protocol {
  if (text !== "http/protobuf" && text !== "http/json") {
    throw badTelemetry(name, PROTOCOLS);
  }
  return text;
}

function protocolNow(option: Protocol | undefined): Protocol {
  const variable = exporterVariable("PROTOCOL");
  if (variable !== "") {
    return protocolOf("OTEL_EXPORTER_OTLP_PROTOCOL", variable);
  }
  const key = programSetting("telemetry.protocol");
  return option ?? (key === "" ? "http/protobuf" : protocolOf("telemetry.protocol", key));
}

/** The URL of the traces of a collector, or `undefined` when nothing says where it is. */
function endpointNow(option: string | undefined): URL | undefined {
  const own = programSetting("OTEL_EXPORTER_OTLP_TRACES_ENDPOINT");
  const base =
    programSetting("OTEL_EXPORTER_OTLP_ENDPOINT") ||
    option ||
    programSetting("telemetry.otlp_endpoint");
  const text = own || base;
  if (text === "") {
    return undefined;
  }
  const url = URL.parse(own || `${base.endsWith("/") ? base.slice(0, -1) : base}${PATH}`);
  if (url === null || (url.protocol !== "http:" && url.protocol !== "https:")) {
    // The URL may have a password, so the error does not say it.
    throw badTelemetry("The endpoint of OTLP", "an URL of `http` or `https`");
  }
  return url;
}

/** Reads `a=1,b=2`, whose values have `%2C` for what the form does not take. */
function pairs(name: string, text: string): Map<string, string> {
  const all = new Map<string, string>();
  for (const pair of text.split(",").filter((one) => one.trim() !== "")) {
    const at = pair.indexOf("=");
    if (at < 1) {
      throw badTelemetry(name, "a list of `name=value`");
    }
    all.set(pair.slice(0, at).trim(), decoded(name, pair.slice(at + 1).trim()));
  }
  return all;
}

function decoded(name: string, value: string): string {
  try {
    return decodeURIComponent(value);
  } catch {
    throw badTelemetry(name, "a list whose values are encoded as in a URL");
  }
}

function resourceNow(options: TelemetryOptions): Map<string, string> {
  const ofOptions = options.resource?.toMap() ?? new Map<string, string>();
  const variable = "OTEL_RESOURCE_ATTRIBUTES";
  const all = new Map([...ofOptions, ...pairs(variable, programSetting(variable))]);
  const name =
    programSetting("OTEL_SERVICE_NAME") ||
    options.serviceName ||
    all.get(NAME) ||
    programSetting("telemetry.service_name") ||
    UNKNOWN;
  all.set(NAME, name);
  return all;
}

function ratioOf(name: string, text: string): Sampler {
  const ratio = text === "" ? 1 : Number(text);
  if (!(ratio >= 0 && ratio <= 1)) {
    throw badTelemetry(name, "a number from 0 to 1");
  }
  return { ratio };
}

/** The sampler of the variable `OTEL_TRACES_SAMPLER`. */
function samplerOf(name: string): Sampler {
  switch (name) {
    case "always_on":
      return "always";
    case "always_off":
      return "never";
    case "parentbased_always_on":
      return "parent";
    case "parentbased_always_off":
      return { ratio: 0 };
    case "traceidratio":
    case "parentbased_traceidratio":
      return ratioOf("OTEL_TRACES_SAMPLER_ARG", programSetting("OTEL_TRACES_SAMPLER_ARG"));
    default:
      throw badTelemetry("OTEL_TRACES_SAMPLER", "a sampler of OpenTelemetry");
  }
}

function samplerNow(option: Sampler | undefined): Sampler {
  const variable = programSetting("OTEL_TRACES_SAMPLER");
  if (variable !== "") {
    return samplerOf(variable);
  }
  if (option !== undefined) {
    return option;
  }
  const key = programSetting("telemetry.sampler");
  if (key === "ratio") {
    return ratioOf("telemetry.ratio", programSetting("telemetry.ratio"));
  }
  return key === "always" || key === "never" ? key : "parent";
}

/** A whole number of a setting as nanoseconds, or `undefined` when nothing sets it. */
function timeOf(name: string, unit: i64): i64 | undefined {
  const text = programSetting(name);
  if (text === "") {
    return undefined;
  }
  if (!/^[1-9][0-9]{0,8}$/.test(text)) {
    throw badTelemetry(name, "a whole number over 0");
  }
  return Duration.nanos(Number(text) * Number(unit)).totalNanos;
}

function intervalNow(option: Duration | undefined): i64 {
  if (option !== undefined && option.totalNanos <= 0) {
    throw badTelemetry("`exportInterval`", "a time over 0");
  }
  return timeOf("OTEL_BSP_SCHEDULE_DELAY", NANOS_PER_MILLI) ??
    option?.totalNanos ??
    timeOf("telemetry.export_interval", NANOS_PER_MICRO) ??
    INTERVAL;
}

function isOff(): boolean {
  return programSetting("OTEL_SDK_DISABLED").toLowerCase() === "true" ||
    programSetting("OTEL_TRACES_EXPORTER") === "none";
}

export function configureTelemetry(options: TelemetryOptions): void {
  if (options.sampler !== undefined) {
    check(options.sampler);
  }
  const sampler = samplerNow(options.sampler);
  const url = endpointNow(options.otlpEndpoint);
  const isJson = protocolNow(options.protocol) === "http/json";
  const interval = intervalNow(options.exportInterval);
  const headers = pairs("OTEL_EXPORTER_OTLP_HEADERS", exporterVariable("HEADERS"));
  const resource = resourceNow(options);
  tracing.sampler = sampler;
  if (url === undefined || isOff()) {
    tracing.export = (): void => {};
    return;
  }
  configure({ url, isJson, interval, headers, resource });
  tracing.export = send;
}

// A program that never calls it has what the environment and `rt.toml` say.
configureTelemetry({});
countDropped();
