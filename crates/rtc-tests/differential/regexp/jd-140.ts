// divergence: JD-140
// The element of a group that took no part in a `split`.

export function run(): string {
  return JSON.stringify("a1b".split(/(1)|(2)/));
}

console.log(run());
