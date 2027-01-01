// About the longest life that a `Duration` has, in a machine that started two days ago, lasts for ever.
// @std: time/clock
import { cached, revalidateTag } from "rt:cache";
import { Duration } from "rt:time";
import { replaceClock } from "rt:time/clock";

const LONGEST = Duration.days(106_751);

let made = 0;

const again = cached(
  () => {
    made += 1;
    return made;
  },
  { life: { revalidate: LONGEST }, tags: ["again"] },
);
const last = cached(
  () => {
    made += 1;
    return made;
  },
  { life: { expire: LONGEST } },
);

export async function run(): Promise<string> {
  const up = Duration.days(2).totalNanos;
  replaceClock({ now: () => up, monotonic: () => up });
  const results = [await again(), await again(), await last(), await last()];
  await revalidateTag("again", { expire: LONGEST });
  results.push(await again());
  replaceClock(null);
  return results.join(" ");
}
