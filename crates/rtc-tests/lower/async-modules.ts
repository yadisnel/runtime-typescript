// The top level of the entry module that waits: `run` is called once it is done.
// @filename: trace.ts
export const trace: string[] = [];

export function note(what: string): number {
  trace.push(what);
  return trace.length;
}

// @filename: settings.ts
import { note } from "./trace";

export async function read(name: string): Promise<string> {
  note("read " + name);
  await null;
  return name + " is read";
}

export const place = note("settings");

// @filename: main.ts
import { place, read } from "./settings";
import { note, trace } from "./trace";

note("start");
const settings = await read("file");
let retries = 0;

while (retries < 2) {
  retries += await given(1);
}

async function given(value: number): Promise<number> {
  return value;
}

let failure = "none";
try {
  await refuse();
} catch (error) {
  failure = error instanceof Error ? error.message : "another";
}

async function refuse(): Promise<void> {
  await undefined;
  throw new Error("refused");
}

note(settings);

export async function run(): Promise<string> {
  await undefined;
  return trace.join(", ") + "; " + String(retries) + " " + String(place) + " " + failure;
}
