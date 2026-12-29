// `this` in what an interface inherits from an intersection is the interface, with an array in the intersection too.

interface First {
  a: number;
  self(): this;
}

interface Second {
  b: number;
  me(): this;
}

type Both = First & Second;

interface Named extends Both {
  c: string;
}

type Listed = Both & string[];

interface Long extends Listed {
  d: string;
}

export function named(value: Named): string {
  value = value.self();
  value = value.me().self().me();
  return value.c;
}

export function long(value: Long): string {
  value = value.self();
  return value.me().d + value.me().join() + value.self().e;
}
