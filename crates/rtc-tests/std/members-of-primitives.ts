interface Named {
  readonly length: number;
  label?: string;
}

interface Sized {
  length: number;
}

function shown({ length, label = "none" }: Named): string {
  return `${length} ${label}`;
}

function read(value: Named): string {
  return `${value.length} ${value.label ?? "-"}`;
}

function written(value: Sized): string {
  try {
    value.length = 1;
    return `written ${value.length}`;
  } catch (error) {
    return `refused ${error instanceof TypeError}`;
  }
}

class Itself {
  valueOf(): Itself {
    return this;
  }

  toString(): string {
    return "7";
  }
}

function sum(value: Itself): string {
  return `${value + ""} ${+value}`;
}

// A primitive given to an interface: a member that it lacks is `undefined`, and it has no place to write.
export function run(): string {
  const { length } = "abc";
  const { length: size, 0: first } = [4, 5];
  return [
    `${length} ${size} ${first}`,
    read("ab"),
    shown("ab"),
    shown([1]),
    shown({ length: 5, label: "l" }),
    read({ length: 5, label: "l" }),
    written("ab"),
    written({ length: 3 }),
    written([1, 2, 3]),
    sum(new Itself()),
    sum("12"),
  ].join("|");
}
