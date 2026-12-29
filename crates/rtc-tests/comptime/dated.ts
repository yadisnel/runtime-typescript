// @dated
// The date of the build, in UTC, and random numbers that are the same in every build and in every call.
const built = comptime(() => new Date());
const local = comptime(() => new Date().getHours());
const first = comptime(() => Math.random());
const second = comptime(() => Math.random());

export function run(): string {
  return `${built.toISOString()} ${local} ${first === second} ${first >= 0 && first < 1}`;
}
