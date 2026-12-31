// @std: trace/settings
// @setting: OTEL_RESOURCE_ATTRIBUTES=service.name=shop%2Cone,team=sales
// @setting: telemetry.export_interval=1800000000
// What the environment says goes before what the program says, and the interval of `rt.toml` may be of half an hour.
import { HashMap } from "rt:collections";
import { Duration } from "rt:time";
import { configureTelemetry } from "rt:trace";
import { resourceNow } from "rt:trace/settings";

export function run(): string {
  const resource = resourceNow({
    serviceName: "own",
    resource: new HashMap([["team", "own"], ["region", "eu"]]),
  });
  configureTelemetry({ exportInterval: Duration.hours(1) });
  return [...resource].map(([name, value]) => `${name}=${value}`).sort().join("\n");
}
