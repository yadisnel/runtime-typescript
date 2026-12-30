// The Web Vitals of the visitors: what `std/ui/client/vitals.ts` sends goes to a histogram for each metric, by the
// route of the page. An application with `observability.rum` in its `rt.toml` imports it without a word.
// @internal

import { HashMap } from "../collections/mod.ts";
import { type BeaconLimits, pathOf, receive } from "../web/beacon_reader.ts";
import { HttpError } from "../web/http_error.ts";
import { type Histogram, metrics } from "./metrics.ts";

export const VITALS_PATH = "/_rt/vitals";
/** A page sends one beacon, with six numbers at most. */
const LIMITS: BeaconLimits = { bytes: 4096, perMinute: 60 };
const MILLISECONDS = 1000;
/** Ten minutes: a longer time is no page that somebody waited for. */
const MOST_MILLISECONDS = 600_000;
const MOST_SHIFT = 1000;
const BAD_REQUEST = 400;

/** What a browser sends once for each page: the times in milliseconds, and only what it could measure. */
interface VitalsBeacon {
  /** The path of the page. */
  path: string;
  lcp?: f64;
  inp?: f64;
  cls?: f64;
  fcp?: f64;
  ttfb?: f64;
}

function timed(name: string, help: string, buckets: readonly f64[]): Histogram {
  return metrics.histogram(name, help, { labels: ["route"], buckets });
}

// Each list has the limits of a good and of a poor page that the definition of the metric gives.
const lcp = timed("rt_web_vitals_lcp_seconds", "Largest Contentful Paint of the pages", [
  0.5, 1, 1.5, 2, 2.5, 3, 4, 6, 10,
]);
const inp = timed("rt_web_vitals_inp_seconds", "Interaction to Next Paint of the pages", [
  0.05, 0.1, 0.2, 0.3, 0.5, 1, 2,
]);
const cls = timed("rt_web_vitals_cls", "Cumulative Layout Shift of the pages", [
  0.01, 0.05, 0.1, 0.15, 0.25, 0.5, 1,
]);
const fcp = timed("rt_web_vitals_fcp_seconds", "First Contentful Paint of the pages", [
  0.5, 1, 1.8, 2.4, 3, 5, 10,
]);
const ttfb = timed("rt_web_vitals_ttfb_seconds", "Time to First Byte of the pages", [
  0.1, 0.2, 0.4, 0.8, 1.2, 1.8, 3, 5,
]);

/** `value`, when it is from 0 to `most`. */
function checked(value: f64 | undefined, most: f64): f64 | undefined {
  if (value !== undefined && !(value >= 0 && value <= most)) {
    throw new HttpError(BAD_REQUEST, "The beacon has a number out of its range");
  }
  return value;
}

function count(beacon: VitalsBeacon, route: string): void {
  const times: [Histogram, f64 | undefined][] = [
    [lcp, beacon.lcp],
    [inp, beacon.inp],
    [fcp, beacon.fcp],
    [ttfb, beacon.ttfb],
  ];
  // Every number is looked at before the first one counts.
  const seconds = times.map(([, time]) => checked(time, MOST_MILLISECONDS));
  const shift = checked(beacon.cls, MOST_SHIFT);
  const labels = new HashMap([["route", route]]);
  for (const [at, [histogram]] of times.entries()) {
    const time = seconds[at];
    if (time !== undefined) {
      histogram.observe(time / MILLISECONDS, labels);
    }
  }
  if (shift !== undefined) {
    cls.observe(shift, labels);
  }
}

receive<VitalsBeacon>(VITALS_PATH, LIMITS, (beacon, _ctx, patternOf) => {
  count(beacon, patternOf(pathOf(beacon.path)));
});
