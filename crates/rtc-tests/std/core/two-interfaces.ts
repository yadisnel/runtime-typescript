// Two interfaces with a field of the same name and functions of other parameters.
interface Traced {
  run: ((name: string, times: number, work: () => string) => string) | undefined;
}

interface Drafts {
  run: ((name: string, work: () => string) => string) | undefined;
}

const traced: Traced = { run: undefined };
const drafts: Drafts = { run: undefined };

export function run(): string {
  traced.run = (name, times, work) => `${name} ${times} ${work()}`;
  drafts.run = (name, work) => `${name} ${work()}`;
  return `${traced.run?.("a", 2, () => "b") ?? ""}, ${drafts.run?.("c", () => "d") ?? ""}`;
}
