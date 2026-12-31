// The metrics and the spans of `rt:nats`, with the names of OpenTelemetry for messages.
import { HashMap } from "../collections/mod.ts";
import { metrics } from "../metrics/metrics.ts";
import { inChild } from "../trace/child.ts";

const messages = metrics.counter("rt_nats_messages_total", "Messages of NATS", {
  labels: ["operation"],
});
const failures = metrics.counter("rt_nats_errors_total", "Requests to NATS that failed", {
  labels: ["operation"],
});
const time = metrics.histogram("rt_nats_request_duration_seconds", "Time until NATS answers", {
  labels: ["operation"],
});

const PUBLISHED = new HashMap([["operation", "publish"]]);
const RECEIVED = new HashMap([["operation", "receive"]]);

export function countPublished(): void {
  messages.inc(1, PUBLISHED);
}

export function countReceived(): void {
  messages.inc(1, RECEIVED);
}

/** Runs something that waits for an answer: a request, or a message for a stream. */
export async function observed<T>(
  operation: "request" | "store",
  subject: string,
  run: () => Promise<T>,
): Promise<T> {
  const labels = new HashMap([["operation", operation]]);
  messages.inc(1, labels);
  const waiting = async (): Promise<T> =>
    await inChild(
      `${operation} ${subject}`,
      operation === "store" ? "producer" : "client",
      [
        ["messaging.system", "nats"],
        ["messaging.operation.name", operation],
        ["messaging.operation.type", "send"],
        ["messaging.destination.name", subject],
      ],
      run,
    );
  try {
    return await time.time(waiting, labels);
  } catch (error) {
    failures.inc(1, labels);
    throw error;
  }
}
