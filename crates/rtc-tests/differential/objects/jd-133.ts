// divergence: JD-133
// A member that a type declares and its object only inherits has no function to give.

interface Valued {
  size: number;
  hasOwnProperty(name: string): boolean;
  toString(): string;
}

function outcome(body: () => string): string {
  try {
    return body();
  } catch (error) {
    return error instanceof TypeError ? error.name : "another error";
  }
}

function asked(valued: Valued): string {
  const read = (): string => typeof valued.toString;
  const called = [outcome(() => String(valued.hasOwnProperty("size"))), outcome(read), outcome(() => valued.toString())];
  return called.join();
}

export function run(): string {
  const own: Valued = { size: 2, hasOwnProperty: (name) => name === "size", toString: () => "two" };
  return `${asked({ size: 1 })};${asked(own)}`;
}

console.log(run());
