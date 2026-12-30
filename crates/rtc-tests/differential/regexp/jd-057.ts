// divergence: JD-057
// A group that took no part is no text.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

function joined(groups: string[]): string {
  return groups.map((group) => typeof group).join();
}

export function run(): string {
  const match = /(a)|(b)/.exec("b");
  return match === null ? "none" : `${match[1]} ${told(() => joined(match))}`;
}

console.log(run());
