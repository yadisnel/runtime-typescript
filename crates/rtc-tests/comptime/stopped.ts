// The build has no date. The clock that never goes back is not one: it stands still, so a result that measures is the same.
import { clock } from "rt:time";

const spent = comptime(() => {
  const start = clock.monotonic();
  let sum = 0;
  for (let at = 0; at < 1_000_000; at += 1) {
    sum += at;
  }
  return `${sum} in ${clock.monotonic().since(start).totalMillis()}`;
});
const at = comptime(() => performance.now());

export function run(): string {
  return `${spent} ms, ${at}`;
}
