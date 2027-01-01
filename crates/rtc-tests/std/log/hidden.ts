// The secrets of the settings are in no text of an entry: neither in the names, nor in what an object turns into.
// @std: log/format, log/secrets
import { type Entry, formatted } from "rt:log/format";
import { remember } from "rt:log/secrets";

class Broken {
  toJSON(): string {
    throw new Error("the key hunter22 is not good");
  }
}

export function run(): string {
  remember("hunter22");
  // One so short hides only the texts that are it.
  remember("it");
  const fields: [string, unknown][] = [
    ["text", "a hunter22 b"],
    ["short", ["it", "with"]],
    ["map", new Map([["hunter22", 1], ["it", 2]])],
    ["object", { "the hunter22": 1 }],
    ["regexp", /hunter22/],
    ["broken", new Broken()],
    ["hunter22", 1],
    ["msg", 1],
    ["msg_", 2],
  ];
  const entry: Entry = {
    time: "2027-01-01T00:00:00.000000Z",
    level: 2,
    message: "m",
    module: "app",
    core: 0,
    span: undefined,
    source: undefined,
    names: fields.map(([name]) => name),
    values: fields.map(([, value]) => value),
  };
  return (["json", "text", "pretty"] as const)
    .map((format) => formatted(entry, format, new Set()))
    .join("");
}
