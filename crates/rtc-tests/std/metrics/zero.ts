import { HashMap } from "rt:collections";
import { metrics } from "rt:metrics";

// The values of the labels are any text, also with the character that has the number 0.

const pairs = metrics.counter("pairs_total", "Pairs.", { labels: ["one", "other"] });

export async function run(): Promise<string> {
  pairs.inc(1, new HashMap([["one", "a\u{0}b"], ["other", "c"]]));
  pairs.inc(1, new HashMap([["one", "a"], ["other", "b\u{0}c"]]));
  const lines = (await metrics.collect())
    .split("\n")
    .filter((line) => line.startsWith("pairs_total{"));
  return lines.map((line) => line.replaceAll("\u{0}", "0")).join("\n");
}
