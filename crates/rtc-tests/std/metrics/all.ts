import { HashMap } from "rt:collections";
import { metrics } from "rt:metrics";

// The tests run on one core that says it is two, so `collect` finds the numbers of the core twice.

function labelled(...entries: [string, string][]): HashMap<string, string> {
  return new HashMap(entries);
}

function codeOf(call: () => void): string {
  try {
    call();
  } catch (error) {
    if (error instanceof Error) {
      return `${error.name} ${error.code ?? "-"}`;
    }
  }
  return "nothing";
}

const visits = metrics.counter("visits_total", "Visits.\nOf \\ each page.", { labels: ["page", "kind"] });
const plain = metrics.counter("plain_total", "Without labels.");
const least = metrics.gauge("least", "The least one.", { aggregate: "min" });
const most = metrics.gauge("most", "The greatest one.", { aggregate: "max" });
const open = metrics.gauge("open", "Those of every core.");
const sizes = metrics.histogram("sizes", "Sizes.", { labels: ["of"], buckets: [1, 2.5] });
const times = metrics.histogram("times_seconds", "Times.");

function wrong(): string[] {
  return [
    codeOf(() => metrics.counter("a b", "")),
    codeOf(() => metrics.counter("a", "", { labels: ["b", "b"] })),
    codeOf(() => metrics.counter("a", "", { labels: ["__b"] })),
    codeOf(() => metrics.histogram("a", "", { labels: ["le"] })),
    codeOf(() => metrics.histogram("a", "", { buckets: [2, 1] })),
    codeOf(() => metrics.gauge("plain_total", "")),
    codeOf(() => metrics.counter("plain_total", "The same one.").inc(2)),
    codeOf(() => plain.inc(-1)),
    codeOf(() => plain.inc(1, labelled(["a", "b"]))),
    codeOf(() => visits.inc(1, labelled(["page", "/"]))),
    codeOf(() => visits.inc(1, labelled(["page", "/"], ["kind", "a"], ["more", "b"]))),
  ];
}

export async function run(): Promise<string> {
  visits.inc(1, labelled(["page", "/a\"b\\\n"], ["kind", "new"]));
  visits.inc(4, labelled(["kind", "new"], ["page", "/"]));
  visits.inc(1, labelled(["page", "/"], ["kind", "new"]));
  least.set(-2.5);
  most.set(Infinity);
  open.set(3);
  open.set(7);
  for (const size of [0.5, 1, 2, 3, 100]) {
    sizes.observe(size, labelled(["of", "x"]));
  }
  const given = await times.time(async () => "given");
  const failed = await times.time(async () => {
    throw new TypeError("no");
  }).catch((error: Error) => error.name);
  const text = await metrics.collect();
  // The metrics that every program has are in `core.ts`.
  const own = text.split("\n").filter((line) => !line.includes("rt_"));
  const lines = own.filter((line) => !line.startsWith("times_seconds_sum") && !line.startsWith("times_seconds_bucket"));
  return [given, failed, ...wrong(), ...lines].join("\n");
}
