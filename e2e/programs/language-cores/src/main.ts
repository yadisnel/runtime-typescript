// What `console`, `setTimeout` and `Math.random` do when every core of a program uses them at once (019 FR-015). Each core
// writes its lines, and the core 0 writes after them what the timers and the generators of all of them gave.
import { coreId, mapCores } from "rt:core";

if (coreId() !== 0) {
  // The core 0 asks while the modules of the others are not initialized: they answer with the values below.
  await new Promise<void>((resolve) => {
    setTimeout(resolve, 50);
  });
}

const LINES = 500;
const TIMERS = 20;
const NUMBERS = 8;
const FILLING = "·".repeat(300);
/** In the executable once, for every core. The test looks for its numbers there. */
const TABLE = [917.0625, 311.03125, 58.015625] as const;

/** How many timers of this core ran, which only this core counts. */
let fired = 0;

/** Waits for a timer and gives the core that ran it. */
function coreOfTimer(delay: number): Promise<number> {
  return new Promise((resolve) => {
    setTimeout(
      () => {
        fired += 1;
        resolve(coreId());
      },
      delay,
    );
  });
}

function writeLines(): void {
  for (let line = 0; line < LINES; line += 1) {
    console.log(`line ${coreId()} ${line} ${FILLING} end`);
  }
}

async function used(): Promise<
  { core: number; timers: number[]; fired: number; numbers: number[]; table: number }
> {
  writeLines();
  const numbers = Array.from({ length: NUMBERS }, () => Math.random());
  const timers = await Promise.all(
    Array.from({ length: TIMERS }, (_, delay) => coreOfTimer(delay)),
  );
  const table = TABLE.reduce((sum, value) => sum + value, 0);
  return { core: coreId(), timers, fired, numbers, table };
}

if (coreId() === 0) {
  for (const { core, timers, fired: count, numbers, table } of await mapCores(() => used())) {
    console.log(`timers ${core} ${count} ${[...new Set(timers)].join(" ")}`);
    console.log(`random ${core} ${numbers.join(" ")}`);
    console.log(`table ${core} ${table}`);
  }
}
