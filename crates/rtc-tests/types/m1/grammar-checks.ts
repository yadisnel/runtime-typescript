function pick<T>(value: T): T {
  return value;
}
const none = pick<>(1);

class Empty<> {}

interface Bare extends {}

class Setter {
  set size(value?: number) {}
}

interface Keys {
  0;
  name: string;
}

export { none, Empty, Setter };
export type { Bare, Keys };
export { undefined };
