// The numbers of every core together, in the text format of Prometheus 0.0.4 (053 FR-002).

import type { Aggregate, Family, Series } from "./registry.ts";

function joined(one: f64, other: f64, aggregate: Aggregate): f64 {
  switch (aggregate) {
    case "sum":
      return one + other;
    case "max":
      return Math.max(one, other);
    case "min":
      return Math.min(one, other);
  }
}

/** Adds the numbers of a core to those of the ones before. */
function add(to: Series, from: Series, family: Family): void {
  const { aggregate, kind } = family.shape;
  if (kind === "gauge" && (to.count === 0 || from.count === 0)) {
    // A core that did not set the gauge has nothing to say of it.
    to.total = to.count === 0 ? from.total : to.total;
  } else {
    to.total = joined(to.total, from.total, aggregate);
  }
  to.count += from.count;
  for (const [at, count] of from.inBucket.entries()) {
    to.inBucket[at] = (to.inBucket[at] ?? 0) + count;
  }
}

function isSameSeries(one: Series, other: Series): boolean {
  return one.values.every((value, at) => value === other.values[at]);
}

function copyOf(series: Series): Series {
  return { ...series, inBucket: [...series.inBucket] };
}

/** One family for each name, with the numbers of all the cores. */
export function merged(cores: readonly (readonly Family[])[]): Family[] {
  const all = new Map<string, Family>();
  for (const family of cores.flat()) {
    const own = all.get(family.shape.name);
    if (own === undefined) {
      all.set(family.shape.name, { shape: family.shape, series: family.series.map(copyOf) });
      continue;
    }
    for (const series of family.series) {
      const same = own.series.find((other) => isSameSeries(other, series));
      if (same === undefined) {
        own.series.push(copyOf(series));
      } else {
        add(same, series, family);
      }
    }
  }
  return [...all.values()].sort((one, other) => one.shape.name < other.shape.name ? -1 : 1);
}

function numberText(value: f64): string {
  if (Number.isNaN(value)) {
    return "NaN";
  }
  return Number.isFinite(value) ? `${value}` : value > 0 ? "+Inf" : "-Inf";
}

function labelText(name: string, value: string): string {
  const text = value.replaceAll("\\", "\\\\").replaceAll("\"", "\\\"").replaceAll("\n", "\\n");
  return `${name}="${text}"`;
}

function braced(labels: readonly string[]): string {
  return labels.length === 0 ? "" : `{${labels.join(",")}}`;
}

function histogramLines(family: Family, series: Series, labels: readonly string[]): string[] {
  const { name, buckets } = family.shape;
  const lines: string[] = [];
  let count = 0;
  for (const [at, inBucket] of series.inBucket.entries()) {
    count += inBucket;
    const limit = labelText("le", numberText(buckets[at] ?? Infinity));
    lines.push(`${name}_bucket${braced([...labels, limit])} ${count}`);
  }
  lines.push(`${name}_sum${braced(labels)} ${numberText(series.total)}`);
  lines.push(`${name}_count${braced(labels)} ${series.count}`);
  return lines;
}

function familyLines(family: Family): string[] {
  const { name, help, kind, labels: names } = family.shape;
  const lines = [
    `# HELP ${name} ${help.replaceAll("\\", "\\\\").replaceAll("\n", "\\n")}`,
    `# TYPE ${name} ${kind}`,
  ];
  for (const series of family.series) {
    const labels = names.map((label, at) => labelText(label, series.values[at] ?? ""));
    if (kind === "histogram") {
      lines.push(...histogramLines(family, series, labels));
    } else {
      lines.push(`${name}${braced(labels)} ${numberText(series.total)}`);
    }
  }
  return lines;
}

/** The text of some families. */
export function exposition(families: readonly Family[]): string {
  return families.map((family) => `${familyLines(family).join("\n")}\n`).join("");
}
