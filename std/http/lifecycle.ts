// What a program does when its process starts, reloads its configuration and ends (054). The numbers are those of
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

type Hook = (core: CoreId) => void | Promise<void>;

const starts: Hook[] = [];
const stops: Hook[] = [];
const reloads: Hook[] = [];

function shown(error: unknown): string {
  return error instanceof Error ? error.stack ?? error.message : String(error);
}

/** Waits for a step; gives the core. */
async function comes(step: i64): Promise<CoreId> {
  const call = new Call(lifecycleModule(), WAIT).number(step);
  await call.start();
  const core = i32(call.numberAt(0));
  call.end();
  return core;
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
async function run(hooks: Hook[], core: CoreId, isStart: boolean): Promise<string[]> {
  const errors: string[] = [];
  for (const hook of hooks) {
    try {
      await hook(core);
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

async function followStop(): Promise<void> {
  const core = await comes(STOP);
  ended(STOP, await run(stops.toReversed(), core, false));
}

async function followReloads(): Promise<void> {
  while (true) {
    const core = await comes(RELOAD);
    ended(RELOAD, await run(reloads, core, false));
  }
}

/**
 * Runs `f` on every core once its modules are initialized and before the process is ready for requests. The hooks run one
 * after another, in the order of the calls. One that throws ends the process with 1.
 */
export function onStart(f: (core: CoreId) => void | Promise<void>): void {
  starts.push(f);
}

/**
 * Runs `f` on every core when its requests have ended, before the process ends. The last hook that was added runs first.
 * One that throws does not stop the others, and then the process ends with 1.
 */
export function onStop(f: (core: CoreId) => void | Promise<void>): void {
  stops.push(f);
}

/** Runs `f` on every core each time that the process gets `SIGHUP`. What it throws goes to the log. */
export function onReload(f: () => void | Promise<void>): void {
  reloads.push(() => f());
}

const _following: Promise<void>[] = [followStart(), followStop(), followReloads()];
