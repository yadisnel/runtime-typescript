// `performance` (021 FR-010).
const lines: string[] = [];
const out = (...values: readonly unknown[]): void => {
  lines.push(values.map(String).join(" "));
};

function failure(run: () => unknown): string {
  try {
    run();
  } catch (error) {
    if (error instanceof Error) {
      return error.name;
    }
  }
  return "no error";
}

const names = (entries: readonly PerformanceEntry[]): string =>
  entries.map(({ name, entryType, startTime, duration }) => `${name}:${entryType}:${startTime}:${duration}`).join();

export function run(): string {
  const before = performance.now();
  out(before >= 0, performance.now() >= before, Math.abs(performance.timeOrigin + before - Date.now()) < 1000);

  const detail = { a: [1] };
  const mark = performance.mark("one", { startTime: 5, detail });
  detail.a.push(2);
  out(mark.name, mark.entryType, mark.startTime, mark.duration, JSON.stringify(mark.detail));
  out(mark instanceof PerformanceMark, mark instanceof PerformanceEntry, JSON.stringify(mark));
  performance.mark("two", { startTime: 9 });
  performance.mark("one", { startTime: 7 });
  out(performance.mark("now").startTime >= before, performance.mark("now").detail);

  const measure = performance.measure("a", "one", "two");
  out(measure.startTime, measure.duration, measure.detail, measure instanceof PerformanceMeasure);
  performance.measure("b", { start: 1, end: 4, detail: "b" });
  performance.measure("c", { start: "two", duration: 2 });
  performance.measure("d", { end: 20, duration: 5 });
  out(performance.measure("e", "now").duration >= 0, performance.measure("f").startTime);
  out(performance.measure("e", undefined, "two").duration);

  out(names(performance.getEntriesByName("one")), names(performance.getEntriesByName("one", "measure")) === "");
  performance.clearMarks("now");
  performance.clearMeasures("e");
  performance.clearMeasures("f");
  out(names(performance.getEntriesByType("mark")));
  out(names(performance.getEntriesByType("measure")));
  performance.clearMeasures();
  performance.clearMarks("two");
  out(names(performance.getEntriesByType("mark")), performance.getEntriesByType("measure").length);
  performance.clearMarks();

  out(failure(() => performance.measure("x", "none")), failure(() => performance.mark("x", { startTime: -1 })));
  out(failure(() => performance.measure("x", { start: 1, end: 2, duration: 1 })));
  out(failure(() => performance.measure("x", { detail: 1 })));
  return lines.join("\n");
}
