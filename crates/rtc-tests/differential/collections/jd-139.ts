// divergence: JD-139
// The members of the other set are read each time that they are called.

export function run(): string {
  const reads: string[] = [];
  const other = {
    size: 3,
    get has(): (value: number) => boolean {
      reads.push("has");
      return (value) => value > 1;
    },
    get keys(): () => IterableIterator<number> {
      reads.push("keys");
      return () => [2, 3].values();
    },
  };
  const shared = new Set([1, 2]).intersection(other);
  return `${[...shared].join()} ${reads.join()}`;
}

console.log(run());
