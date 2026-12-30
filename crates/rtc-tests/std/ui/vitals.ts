// What a page sends of how it went and of its errors. The entries are those that a browser gives.
// @filename: rt:client/mod.ts
export { sentOf } from "../ui/client/errors.ts";
export { Interactions, Shifts, Vitals } from "../ui/client/vitals.ts";
// @filename: main.ts
import { Interactions, sentOf, Shifts, Vitals } from "rt:client";

function shifts(all: [number, number][]): string {
  const own = new Shifts();
  for (const [startTime, value] of all) {
    own.add({ startTime, value, duration: 0, name: "" });
  }
  return own.most.toFixed(2);
}

function interactions(times: number[], count?: number): string {
  const own = new Interactions();
  for (const [at, duration] of times.entries()) {
    own.add({ startTime: 0, duration, name: "click", interactionId: 100 + at * 7 });
  }
  return `${own.time(count)}`;
}

/** The events of one interaction count as the longest of them, and one of no interaction does not count. */
function events(): string {
  const own = new Interactions();
  own.add({ startTime: 0, duration: 900, name: "scroll" });
  const none = own.time();
  for (const duration of [50, 200, 80]) {
    own.add({ startTime: 0, duration, name: "click", interactionId: 3 });
  }
  own.add({ startTime: 0, duration: 100, name: "click", interactionId: 10 });
  return `${none} ${own.time()} ${own.time(50)} ${own.time(1000)}`;
}

function page(isSeen: boolean, activationStart: number, responseStart: number): string {
  const vitals = new Vitals(isSeen, {
    startTime: 0,
    duration: 0,
    name: "",
    activationStart,
    responseStart,
  });
  vitals.add("paint", { startTime: 80, duration: 0, name: "first-paint" });
  vitals.add("paint", { startTime: 90, duration: 0, name: "first-contentful-paint" });
  vitals.add("largest-contentful-paint", { startTime: 95, duration: 0, name: "" });
  vitals.add("largest-contentful-paint", { startTime: 300, duration: 0, name: "" });
  vitals.add("layout-shift", { startTime: 1, duration: 0, name: "", value: 0.5, hadRecentInput: true });
  vitals.add("layout-shift", { startTime: 1, duration: 0, name: "", value: 0.25 });
  vitals.add("event", { startTime: 1, duration: 48, name: "click", interactionId: 5 });
  return JSON.stringify(vitals.measured("/a", isSeen));
}

export async function run(): Promise<string> {
  const long = sentOf(new RangeError("m".repeat(2000)), "cart", "/a");
  return [
    shifts([]),
    shifts([[0, 0.1], [900, 0.1], [1800, 0.1]]),
    shifts([[0, 0.1], [1000, 0.3], [2500, 0.2]]),
    shifts([[0, 0.1], [900, 0.1], [1800, 0.1], [2700, 0.1], [3600, 0.1], [4500, 0.1], [5400, 0.1]]),
    interactions([40, 300, 100]),
    interactions(Array.from({ length: 60 }, (_, at) => at)),
    interactions([40, 300, 100], 120),
    events(),
    page(true, 0, 20),
    page(true, 100, 20),
    page(false, 0, 0),
    `${long.name} ${long.message.length} ${long.stack.length <= 4000}`,
    JSON.stringify({ ...sentOf("a text", "", "/b"), stack: "" }),
  ].join("\n");
}
