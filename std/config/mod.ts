// `rt:config` (039): the settings of an application, typed, with everything that is wrong with them told at once.

import type { Result } from "rt:result";
import type { ValidationError } from "rt:validate";

import { terminalWrite } from "../cli/native.ts";
import { exit } from "../cli/process.ts";
import { retyped } from "../lang/native.ts";
import { type ConfigSources, load, type Loaded } from "./load.ts";
import { reloadCount, reloadWait } from "./native.ts";
import { masked, shown } from "./secrets.ts";
import { type ConfigSpec, type Group, settingsOf } from "./spec.ts";

export * as env from "./env.ts";
export type { ConfigSources } from "./load.ts";
export type { ConfigField, ConfigSpec } from "./spec.ts";

const STDERR: i64 = 2;
/** `EX_CONFIG` of `sysexits.h`. */
const CONFIGURATION_EXIT_CODE = 78;

/** The settings of an application, before they are read. */
export interface ConfigDef<T> {
  /** Reads them from some sources. */
  readonly load: (sources: ConfigSources, reloads: i64) => Result<Loaded<T>, ValidationError>;
  readonly settings: Group;
}

/** Settings of the type of the application, which this module does not know and its callers do. */
interface Settings {
  readonly isSettings?: true;
}

/** What `defineConfig` was called with last. */
interface Defined {
  readonly settings: Group;
  readonly load: (reloads: i64) => Result<Current, ValidationError>;
}

/** The settings that `config` gives, with their JSON. */
interface Current {
  readonly value: Settings;
  readonly json: string;
  readonly warnings: readonly string[];
}

type Listener = (next: Settings, previous: Settings) => void;

let defined: Defined | null = null;
let current: Current | null = null;
let following: Promise<void> | null = null;
const listeners: Listener[] = [];

/** Says what settings the application has. Those defined last are the ones that `config` gives. */
export function defineConfig<T>(spec: ConfigSpec<T>): ConfigDef<T> {
  const settings = settingsOf<T>(spec);
  defined = {
    settings,
    load: (reloads) => load<T>(settings, {}, reloads).map(({ value, warnings }) => {
        return { value: retyped<T, Settings>(value), json: JSON.stringify(value), warnings };
      }),
  };
  current = null;
  return { load: (sources, reloads) => load<T>(settings, sources, reloads), settings };
}

/** Reads some settings from the sources given, or from those of the process. */
export function loadConfig<T>(def: ConfigDef<T>, sources: ConfigSources = {}): Result<
  T,
  ValidationError,
> {
  return def.load(sources, reloadCount()).map((loaded) => loaded.value);
}

function write(lines: readonly string[]): void {
  terminalWrite(STDERR, lines.map((line) => `${masked(line)}\n`).join(""));
}

/** Calls a function of `onConfigReload`. One that fails leaves the others and the next reloads as they are. */
function tell(listener: Listener, next: Settings, previous: Settings): void {
  try {
    listener(next, previous);
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    write([`A function of onConfigReload has failed: ${message}`]);
  }
}

/** Reads the settings of the process again each time that it is told to. */
async function followReloads(): Promise<void> {
  let seen = reloadCount();
  while (true) {
    await reloadWait(seen);
    seen = reloadCount();
    const [previous, loaded] = [current, defined?.load(seen)];
    if (previous === null || loaded === undefined) {
      continue;
    }
    if (loaded.isErr()) {
      write([
        "The settings stay as they were, because the new ones are wrong:",
        loaded.error.message,
      ]);
      continue;
    }
    const next = loaded.value;
    write(next.warnings.map((warning) => `warning: ${warning}`));
    current = next;
    for (const listener of listeners) {
      tell(listener, next.value, previous.value);
    }
  }
}

/** The settings of the process. The first call reads them; when they are wrong it says why and ends the process. */
function loadedOnce(def: Defined): Current {
  if (current !== null) {
    return current;
  }
  const loaded = def.load(reloadCount());
  if (loaded.isErr()) {
    write([loaded.error.message]);
    return exit(CONFIGURATION_EXIT_CODE);
  }
  const first = loaded.value;
  write(first.warnings.map((warning) => `warning: ${warning}`));
  current = first;
  if (following === null) {
    following = followReloads();
  }
  return first;
}

function definedOnce(): Defined {
  if (defined === null) {
    throw new Error("The application defines no settings: call defineConfig() in src/config.ts");
  }
  return defined;
}

/** The settings of the application, whose type is that of its `defineConfig`. */
export function config<T>(): Readonly<T> {
  return retyped<Settings, Readonly<T>>(loadedOnce(definedOnce()).value);
}

/** Calls `f` with the settings each time that they are read again, after `config` gives the new ones. */
export function onConfigReload<T>(f: (next: Readonly<T>, previous: Readonly<T>) => void): void {
  listeners.push((next, previous) =>
    f(retyped<Settings, Readonly<T>>(next), retyped<Settings, Readonly<T>>(previous)));
}

/** The settings of the process as `/_rt/config` shows them: JSON, with `***` in the place of the secrets. */
export function configJson(): string {
  const def = definedOnce();
  return shown(def.settings, loadedOnce(def).json);
}
