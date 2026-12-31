// A member of `Object` that a type declares and its object only inherits has no function to give (JD-133).
interface Valued {
  size: number;
  valueOf(): unknown;
  hasOwnProperty(name: string): boolean;
  toString(): string;
}

class Sized {
  size = 2;
}

function outcome(body: () => string): string {
  try {
    return body();
  } catch (error) {
    return error instanceof TypeError ? `${error.code}` : "other";
  }
}

function tried(valued: Valued): string {
  const read = (): string => {
    const text = valued.toString;
    return typeof text;
  };
  return [
    outcome(() => String(valued.valueOf())),
    outcome(() => String(valued.hasOwnProperty("size"))),
    outcome(read),
    outcome(() => valued.toString()),
  ].join(" ");
}

export function run(): string {
  const own: Valued = {
    size: 3,
    valueOf: () => 3,
    hasOwnProperty: (name) => name === "size",
    toString: () => "three",
  };
  return [tried({ size: 1 }), tried(new Sized()), tried(own)].join("\n");
}
