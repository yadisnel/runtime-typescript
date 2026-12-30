// What the metrics of a client count while something runs (037 FR-006).
import { metrics } from "rt:metrics";

async function valuesOf(series: string[]): Promise<number[]> {
  const lines = (await metrics.collect()).split("\n");
  return series.map((each) => {
    const line = lines.find((one) => one.startsWith(`${each} `));
    return line === undefined ? 0 : Number(line.slice(each.length + 1));
  });
}

/** Runs `work` and gives how much each series grew. */
export async function counted(series: string[], work: () => Promise<void>): Promise<string[]> {
  const before = await valuesOf(series);
  await work();
  const after = await valuesOf(series);
  return series.map((each, at) => `${each} ${(after[at] ?? 0) - (before[at] ?? 0)}`);
}
