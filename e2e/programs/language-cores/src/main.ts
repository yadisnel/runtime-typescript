// What `console`, `setTimeout` and `Math.random` do when every core of a program uses them at once (019 FR-015). Each core
// writes its lines, and the core 0 writes after them what the timers and the generators of all of them gave.
import { coreId, mapCores } from "rt:core";

const LINES = 500;
const TIMERS = 20;
const NUMBERS = 8;
const FILLING = "·".repeat(300);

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
  { core: number; timers: number[]; fired: number; numbers: number[] }
> {
  writeLines();
  const numbers = Array.from({ length: NUMBERS }, () => Math.random());
  const timers = await Promise.all(
    Array.from({ length: TIMERS }, (_, delay) => coreOfTimer(delay)),
  );
  return { core: coreId(), timers, fired, numbers };
}

if (coreId() === 0) {
  for (const { core, timers, fired: count, numbers } of await mapCores(() => used())) {
    console.log(`timers ${core} ${count} ${[...new Set(timers)].join(" ")}`);
    console.log(`random ${core} ${numbers.join(" ")}`);
  }
}
