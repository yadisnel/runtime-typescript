// A variable with a number of 64 bits keeps all its digits, and a list, an object and each of their parts are secrets when
// their setting is one.
// @std: log/secrets

import { HashMap } from "rt:collections";
import { defineConfig, loadConfig } from "rt:config";
import { masked } from "rt:log/secrets";

interface Settings {
  big: i64;
  low: i64;
  bigs: i64[];
  keys: string[];
  places: { name: string; codes: i64[] }[];
  none: string[];
}

const def = defineConfig<Settings>({
  keys: { secret: true },
  places: { secret: true },
  none: { secret: true },
});

function read(variables: readonly (readonly [string, string])[]): string {
  const loaded = loadConfig(def, { env: new HashMap(variables), files: [] });
  return loaded.isOk() ? JSON.stringify(loaded.value) : loaded.error.message;
}

export function run(): string {
  const big = ["APP_BIG", "9007199254740993"] as const;
  const low = ["APP_LOW", " -9223372036854775808 "] as const;
  const places = [
    "APP_PLACES",
    `[ { "name" : "the, \\"first\\"" , "codes" : [ 9007199254740995, 12345 ] } ]`,
  ] as const;
  const lists = [["APP_KEYS", "one-key, other-key"], ["APP_NONE", "[ ]"]] as const;
  return [
    read([big, low, ["APP_BIGS", "9007199254740993,-1"], places, ...lists]),
    read([["APP_BIG", "9223372036854775808"], low, ["APP_BIGS", "[1, 2 ]"], places, ...lists]),
    masked('with other-key, one-key, 12345, 9007199254740995 and the, "first" of 1234'),
  ].join("\n");
}
