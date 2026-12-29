// What a test replaced, to put it back when it ends (055 FR-004).

/** Puts something back, and gives what the test did wrong with it. */
type Restore = () => string[];

const restores: Restore[] = [];

export function onEnd(restore: Restore): void {
  restores.push(restore);
}

/** Puts back everything that the test replaced, the last thing first. */
export function restoreMocks(): string[] {
  const problems: string[] = [];
  while (restores.length > 0) {
    problems.push(...(restores.pop()?.() ?? []));
  }
  return problems;
}
