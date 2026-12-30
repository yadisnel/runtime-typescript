// divergence: JD-101
// A function that declares its `this`, called through types that say it and that do not.

interface Named {
  name: string;
}

interface Holder extends Named {
  hidden: () => string;
  said(this: Named): string;
}

function shown(this: Named): string {
  return this.name;
}

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

export function run(): string {
  const holder: Holder = { name: "a", hidden: shown, said: shown };
  return `${told(() => holder.said())} ${told(() => holder.hidden())}`;
}

console.log(run());
