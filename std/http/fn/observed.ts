// The metrics and the spans of the requests to the server functions (044 FR-011).
import { HashMap } from "../../collections/mod.ts";
import { metrics } from "../../metrics/metrics.ts";
import { inChild } from "../../trace/child.ts";
import type { FunctionKind } from "./function.ts";

const labels = ["function", "kind"];
const total = metrics.counter("rt_fn_calls_total", "Requests to a server function", { labels });
const time = metrics.histogram("rt_fn_duration_seconds", "Time of a server function", { labels });

/** Runs `answer`, which gives the answer of the function called `name`. */
export async function observed<T>(
  name: string,
  kind: FunctionKind,
  answer: () => Promise<T>,
): Promise<T> {
  const of = new HashMap([["function", name], ["kind", kind]]);
  total.inc(1, of);
  return await time.time(
    async () =>
      await inChild(
        `${kind} ${name}`,
        "internal",
        [["code.function.name", name], ["rt.function.kind", kind]],
        answer,
      ),
    of,
  );
}
