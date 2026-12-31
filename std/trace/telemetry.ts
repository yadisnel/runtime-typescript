// `configureTelemetry`. A variable of the environment goes before an option, and an option before the table
// `telemetry` of `rt.toml`, as in `rt:log`.

import type { HashMap } from "../collections/mod.ts";
import { Duration } from "../time/duration.ts";
import { configure, send } from "./calls.ts";
import { countDropped } from "./dropped.ts";
import { badTelemetry } from "./errors.ts";
import { programSetting } from "./native.ts";
import { check, type Sampler } from "./sampler.ts";
import {
  exporterVariable,
  pairs,
  pathOf,
  type Protocol,
  protocolNow,
  resourceNow,
  urlOf,
} from "./settings.ts";
import { tracing } from "./span.ts";

interface TelemetryOptions {
  serviceName?: string;
  otlpEndpoint?: string;
  protocol?: Protocol;
  sampler?: Sampler;
  resource?: HashMap<string, string>;
  exportInterval?: Duration;
}

const PATH = "/v1/traces";
/** The defaults of OpenTelemetry. */
const INTERVAL: i64 = 5_000_000_000;
const NANOS_PER_MILLI: i64 = 1_000_000;
const NANOS_PER_MICRO: i64 = 1_000;
/** The longest interval: more than a century, which 64 bits hold. */
const LONGEST = 2 ** 62;

/** The URL of the traces of a collector, or `undefined` when nothing says where it is. */
function endpointNow(option: string | undefined): URL | undefined {
  const own = programSetting("OTEL_EXPORTER_OTLP_TRACES_ENDPOINT");
  const base =
    programSetting("OTEL_EXPORTER_OTLP_ENDPOINT") ||
    option ||
    programSetting("telemetry.otlp_endpoint");
  if (own === "" && base === "") {
    return undefined;
  }
  return urlOf("The endpoint of OTLP", own || pathOf(base, PATH));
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
  const nanos = Number(text) * Number(unit);
  if (!/^[1-9][0-9]*$/.test(text) || nanos > LONGEST) {
    throw badTelemetry(name, "a whole number over 0");
  }
  return Duration.nanos(nanos).totalNanos;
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

/**
 * Says where the traces go and under what name.
 * @example
 * ```ts
 * configureTelemetry({ serviceName: "shop", otlpEndpoint: "http://localhost:4318" });
 * ```
 */
export function configureTelemetry(options: TelemetryOptions): void {
  if (options.sampler !== undefined) {
    check(options.sampler);
  }
  const sampler = samplerNow(options.sampler);
  const url = endpointNow(options.otlpEndpoint);
  const encoding = protocolNow("TRACES", options.protocol);
  const interval = intervalNow(options.exportInterval);
  const headers = pairs("OTEL_EXPORTER_OTLP_HEADERS", exporterVariable("TRACES", "HEADERS"));
  const resource = resourceNow(options);
  tracing.sampler = sampler;
  tracing.isExported = url !== undefined && !isOff();
  if (url === undefined || !tracing.isExported) {
    tracing.export = (): void => {};
    return;
  }
  configure({ url, encoding, interval, headers, resource });
  tracing.export = send;
}

// A program that never calls it has what the environment and `rt.toml` say.
configureTelemetry({});
countDropped("spans");
