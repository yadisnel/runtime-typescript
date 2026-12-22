export function run(): string {
  let reads = 0;
  const base = {
    set z(value: number) {
      reads += value;
    },
    y: 1,
    get z() {
      reads++;
      return 5;
    },
    get list() {
      return [reads];
    },
  };
  const names = Object.keys(base).join();
  const before = reads;
  const values = Object.values(base).length;
  const whole = { ...base, y: 7 };
  const { list, ...rest } = base;
  return `${names} ${before} ${values} ${reads} ${whole.y} ${whole.z} ${whole.list[0]} ${list[0]} ${rest.z} ${reads}`;
}
