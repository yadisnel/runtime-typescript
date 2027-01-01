// What a test replaced and what it opened, to put it back and close it when it ends.

/** Puts something back, and gives what the test did wrong with it. */
type Restore = () => string[];

/** Something that takes its time. */
type Later = () => Promise<void>;

export const LEFT_TIMER = "the test left a timer that has not ended";

const restores: Restore[] = [];
const failures: Later[] = [];
const closes: Later[] = [];

export function onEnd(restore: Restore): void {
  restores.push(restore);
}

/** Calls `tell` if the test that runs fails, before anything closes. */
export function onFailure(tell: Later): void {
  failures.push(tell);
}

/** Calls `close` when the test that runs ends. */
export function onClose(close: Later): void {
  closes.push(close);
}

/** Tells what a test that fails has to tell. */
export async function tellFailure(): Promise<void> {
  while (failures.length > 0) {
    await failures.shift()?.();
  }
}

/** Closes what the test opened, the last thing first. */
export async function closeOpened(): Promise<void> {
  failures.splice(0);
  while (closes.length > 0) {
    await closes.pop()?.();
  }
}

/** Puts back everything that the test replaced, the last thing first. */
export function restoreMocks(): string[] {
  const problems: string[] = [];
  while (restores.length > 0) {
    problems.push(...(restores.pop()?.() ?? []));
  }
  return problems;
}
