// divergence: JD-050
// An overload gives a value of its type.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

function read(name: "one"): number;
function read(name: "two"): string;
function read(name: string): number | string {
  return name.length;
}

export function run(): string {
  return told(() => read("two"));
}

console.log(run());
