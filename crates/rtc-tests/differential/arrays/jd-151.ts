// divergence: JD-151
// The function of `map` makes the array shorter.

export function run(): string {
  const list = [1, 2, 3, 4, 5];
  const doubled = list.map((value) => {
    list.length = 2;
    return value * 2;
  });
  return `${doubled.length} ${doubled.join()}`;
}

console.log(run());
