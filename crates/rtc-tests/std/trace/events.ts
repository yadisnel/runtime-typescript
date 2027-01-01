// @std: trace/span
// What a program adds to its spans: events with their attributes, and errors that do not end them.
import { HashMap } from "rt:collections";
import { trace } from "rt:trace";
import { tracing } from "rt:trace/span";

const lines: string[] = [];

tracing.isExported = true;
tracing.sampler = "always";
tracing.export = ({ name, start, end, events, failure }) => {
  lines.push(`${name} ${events.length} ${failure ?? "no failure"}`);
  for (const event of events) {
    const inTime = event.time >= start && event.time <= end;
    const shown = [...event.attributes]
      .filter(([key]) => key !== "exception.stacktrace")
      .map(([key, value]) => `${key}=${value}`)
      .sort();
    lines.push(`  ${event.name} ${inTime} ${shown.join(" ")}`);
  }
};

export async function run(): Promise<string> {
  await trace.span("plain", async () => 0);
  await trace.span("events", async (span) => {
    span.addEvent("cache.miss");
    const given = new HashMap<string, string | boolean>([["key", "a"], ["isOld", true]]);
    span.addEvent("loaded", given);
    // The event has what the attributes were.
    given.set("key", "b");
  });
  const answer = await trace.span("recovered", async (span) => {
    try {
      throw new RangeError("too far");
    } catch (error) {
      if (error instanceof Error) {
        span.recordError(error);
      }
    }
    return "answered";
  });
  lines.push(answer);
  tracing.sampler = "never";
  await trace.span("nobody looks", async (span) => {
    span.addEvent("one");
    span.recordError(new Error("no"));
  });
  return lines.join("\n");
}
