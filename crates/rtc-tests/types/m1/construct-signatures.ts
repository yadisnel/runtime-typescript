class Box {
  constructor(readonly label: string) {}
}

function create<T>(ctor: new (label: string) => T): T {
  return new ctor(42);
}

interface Factory<T> {
  new (label: string): T;
  new (label: string, size: number): T;
}

function build<T>(factory: Factory<T>): T {
  const one = new factory("a");
  const two = new factory("a", 2);
  const wrong = new factory(1, 2, 3);
  return one;
}

const made: Box = create(Box);
const built = build<Box>(Box);
const label: number = new Box("a").label;

export { made, built, label };

interface Plain {
  make: (x: number) => number[];
  build: new (x: number) => number[];
}
interface Generic extends Plain {
  make: <T>(x: T) => T[];
  build: new <T>(x: T) => T[];
}
class Needs {
  constructor(readonly x: number) {}
}
const noArgs: { new (): Needs } = Needs;
const anyShape: { new (): { label: string } } = class {};
export type { Generic };
export { noArgs, anyShape };
const cast = class {
  label = "a";
} as new () => { label: string };
const castBack = Box as new (label: string) => Box;
export { cast, castBack };
