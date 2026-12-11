// milestone: M0
interface Options {
  name: string;
  retries?: number;
  verbose?: boolean;
}

function describe(o: Options): string {
  const retries = o.retries ?? 3;
  const verbose = o.verbose === true ? "verbose" : "quiet";
  return `${o.name} ${retries} ${verbose} ${"retries" in o}`;
}

function main(): void {
  console.log(describe({ name: "a" }));
  console.log(describe({ name: "b", retries: 0 }));
  console.log(describe({ name: "c", verbose: true }));
  const o: Options = { name: "d" };
  o.retries = 5;
  console.log(describe(o));
}

main();
