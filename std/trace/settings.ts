// What the exporters of the traces and of the errors read from the environment and from `rt.toml`.

import type { HashMap } from "../collections/mod.ts";
import type { Encoding } from "./calls.ts";
import { badTelemetry } from "./errors.ts";
import { programSetting } from "./native.ts";

export type Protocol = "http/protobuf" | "http/json";
/** The name of what is exported in the variables of OpenTelemetry. */
type Signal = "TRACES" | "LOGS";

/** What a program says of itself. */
interface Described {
  serviceName?: string;
  resource?: HashMap<string, string>;
}

const NAME = "service.name";
const VERSION = "service.version";
const UNKNOWN = "unknown_service";
const PROTOCOLS = "`http/protobuf` or `http/json`";

/** A variable of the exporter: the one of `signal` goes before the one of every signal. */
export function exporterVariable(signal: Signal, name: string): string {
  return programSetting(`OTEL_EXPORTER_OTLP_${signal}_${name}`) ||
    programSetting(`OTEL_EXPORTER_OTLP_${name}`);
}

function protocolOf(name: string, text: string): Protocol {
  if (text !== "http/protobuf" && text !== "http/json") {
    throw badTelemetry(name, PROTOCOLS);
  }
  return text;
}

/** How the bodies of `signal` are written. */
export function protocolNow(signal: Signal, option: Protocol | undefined): Encoding {
  const variable = exporterVariable(signal, "PROTOCOL");
  const key = programSetting("telemetry.protocol");
  let protocol = option ?? "http/protobuf";
  if (variable !== "") {
    protocol = protocolOf("OTEL_EXPORTER_OTLP_PROTOCOL", variable);
  } else if (option === undefined && key !== "") {
    protocol = protocolOf("telemetry.protocol", key);
  }
  return protocol === "http/json" ? "json" : "protobuf";
}

/** The URL that `text` writes, which the settings call `name`. It may have a password, so the error does not say it. */
export function urlOf(name: string, text: string): URL {
  const url = URL.parse(text);
  if (url === null || (url.protocol !== "http:" && url.protocol !== "https:")) {
    throw badTelemetry(name, "an URL of `http` or `https`");
  }
  return url;
}

/** The URL of `path` in the collector at `base`. */
export function pathOf(base: string, path: string): string {
  return `${base.endsWith("/") ? base.slice(0, -1) : base}${path}`;
}

/** Reads `a=1,b=2`, whose values have `%2C` for what the form does not take. */
export function pairs(name: string, text: string): Map<string, string> {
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

/** The attributes of the program. */
export function resourceNow(options: Described): Map<string, string> {
  const ofOptions = options.resource?.toMap() ?? new Map<string, string>();
  const variable = "OTEL_RESOURCE_ATTRIBUTES";
  const ofEnvironment = pairs(variable, programSetting(variable));
  const all = new Map([...ofOptions, ...ofEnvironment]);
  const name =
    programSetting("OTEL_SERVICE_NAME") ||
    ofEnvironment.get(NAME) ||
    options.serviceName ||
    ofOptions.get(NAME) ||
    programSetting("telemetry.service_name") ||
    UNKNOWN;
  all.set(NAME, name);
  const version = programSetting("package.version");
  if (version !== "" && !all.has(VERSION)) {
    all.set(VERSION, version);
  }
  return all;
}
