// What a program does when its process starts, reloads its configuration and ends. The numbers are those of
// `crates/rt-abi/src/lifecycle.rs`, which says when each step comes.
import { Call } from "../lang/calls.ts";
import type { CoreId } from "../lang/cores.ts";
import { i32 } from "../num/mod.ts";
import { lifecycleModule } from "./native.ts";

const WAIT: i64 = 0;
const DONE: i64 = 1;

const START: i64 = 0;
const STOP: i64 = 1;
const RELOAD: i64 = 2;
const CONFIGURE: i64 = 3;

type HookOf<Given> = (given: Given) => void | Promise<void>;
type Hook = HookOf<CoreId>;

/** What the library does before the end. A test gives `over`, after which it waits for nothing more. */
type Drain = (over: Promise<void> | undefined) => Promise<void>;

/** `migrations` says whether to run them (`std/sql/start.ts`). */
type ConfigureHook = HookOf<i64>;

const starts: Hook[] = [];
const stops: Hook[] = [];
const reloads: Hook[] = [];
/** What the library does before the hooks of the end, which close what the program opened. */
const drains: Drain[] = [];
const configures: ConfigureHook[] = [];

function shown(error: unknown): string {
  return error instanceof Error ? error.stack ?? error.message : String(error);
}

/** Waits for a step; gives the core. */
async function comes(step: i64): Promise<CoreId> {
  const call = await stepOf(step);
  const core = i32(call.numberAt(0));
  call.end();
  return core;
}

async function stepOf(step: i64): Promise<Call> {
  const call = new Call(lifecycleModule(), WAIT).number(step);
  await call.start();
  return call;
}

function ended(step: i64, errors: string[]): void {
  const call = new Call(lifecycleModule(), DONE).number(step);
  for (const error of errors) {
    call.text(error);
  }
  call.now();
  call.end();
}

/** Runs the hooks one after another. The first error ends those of a start, for the program does not go on. */
async function run<Given>(hooks: readonly HookOf<Given>[], given: Given, isStart: boolean): Promise<
  string[]
> {
  const errors: string[] = [];
  for (const hook of hooks) {
    try {
      await hook(given);
    } catch (error) {
      errors.push(shown(error));
      if (isStart) {
        break;
      }
    }
  }
  return errors;
}

async function followStart(): Promise<void> {
  const core = await comes(START);
  ended(START, await run(starts, core, true));
}

/** The hooks of the end, in their order. Those of the program may leave work for those of the library. */
function ending(over?: Promise<void>): Hook[] {
  const own = drains.map((drain): Hook => () => drain(over));
  return [...own, ...stops.toReversed(), ...own];
}

async function followStop(): Promise<void> {
  const core = await comes(STOP);
  ended(STOP, await run(ending(), core, false));
}

async function followReloads(): Promise<void> {
  while (true) {
    const core = await comes(RELOAD);
    ended(RELOAD, await run(reloads, core, false));
  }
}

async function followConfigure(): Promise<void> {
  const call = await stepOf(CONFIGURE);
  const migrations = call.numberAt(1);
  call.end();
  ended(CONFIGURE, await run(configures, migrations, true));
}

/**
 * Runs `f` on every core of a server once its modules are initialized and before any core listens, first of all when it
 * `isFirst`. One that throws ends the process.
 */
export function beforeListening(f: ConfigureHook, isFirst: boolean): void {
  if (isFirst) {
    configures.unshift(f);
  } else {
    configures.push(f);
  }
}

/**
 * Runs `f` on every core once its modules are initialized and before the process is ready for requests. The hooks run one
 * after another, in the order of the calls. One that throws ends the process with 1.
 * @example
 * ```ts
 * onStart(async (core) => console.log(`core ${core} is ready`));
 * ```
 */
export function onStart(f: (core: CoreId) => void | Promise<void>): void {
  starts.push(f);
}

/**
 * Runs `f` on every core when its requests have ended, before the process ends. The last hook that was added runs first.
 * One that throws does not stop the others, and then the process ends with 1.
 * @example
 * ```ts
 * onStop((core) => console.log(`core ${core} ends`));
 * ```
 */
export function onStop(f: (core: CoreId) => void | Promise<void>): void {
  stops.push(f);
}

/** Runs `f` when the requests have ended, before the hooks of `onStop` and after them. */
export function beforeStops(f: Drain): void {
  drains.push(f);
}

/**
 * Runs `f` on every core each time that the process gets `SIGHUP`. What it throws goes to the log.
 * @example
 * ```ts
 * onReload(() => console.log("the settings are read again"));
 * ```
 */
export function onReload(f: () => void | Promise<void>): void {
  reloads.push(() => f());
}

function throwAll(errors: readonly string[]): void {
  if (errors.length > 0) {
    throw new Error(errors.join("\n"));
  }
}

/** Runs the hooks of `onStart` for a test, which has no server that does it. */
export async function startHooks(core: CoreId): Promise<void> {
  throwAll(await run(starts, core, true));
}

/**
 * Runs those of `onStop`, and throws the errors that they gave. With `over`, the program goes on for other tests: the
 * runs of the tasks that have failed are not tried again, and nobody waits for one after `over`.
 */
export async function stopHooks(core: CoreId, over?: Promise<void>): Promise<void> {
  throwAll(await run(ending(over), core, false));
}

const _following: Promise<void>[] = [
  followConfigure(),
  followStart(),
  followStop(),
  followReloads(),
];
