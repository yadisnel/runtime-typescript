// `WeakMap` and `WeakSet` with keys of every kind, while the keys are alive.
class Point {
  constructor(readonly x: number) {}
}

type Key = Point | number[] | (() => number);

function adder(by: number): () => number {
  return () => by + 1;
}

function plain(): number {
  return 0;
}

function kinds(): string {
  const point = new Point(1);
  const list = [1, 2];
  const [one, other] = [adder(1), adder(1)];
  const map = new WeakMap<Key, string>([[point, "point"], [list, "list"], [one, "one"]]);
  map.set(other, "other").set(plain, "plain");
  const keys: Key[] = [point, list, one, other, plain, new Point(1), [1, 2], adder(1)];
  return keys.map((key) => `${map.get(key)} ${map.has(key)}`).join();
}

function changes(): string {
  const map = new WeakMap<object, number>();
  const key = {};
  const out = [map.get(key), map.delete(key), map.set(key, 1) === map, map.get(key)];
  map.set(key, 2);
  out.push(map.get(key), map.delete(key), map.delete(key), map.has(key), map.set(key, 3).get(key));
  return out.join();
}

/** Many keys, some of them taken out on the way: the table grows and uses its slots again. */
function many(): string {
  const map = new WeakMap<Point, Point>();
  const points: Point[] = [];
  for (let i = 0; i < 1000; i++) {
    const point = new Point(i);
    points.push(point);
    map.set(point, new Point(i * 2));
    if (i % 3 === 0) {
      map.delete(points[i >> 1]!);
    }
  }
  let sum = 0;
  let missing = 0;
  for (const point of points) {
    const value = map.get(point);
    if (value === undefined) {
      missing += 1;
    } else {
      sum += value.x - point.x;
    }
  }
  return `${sum} ${missing}`;
}

/** The same few keys in and out. */
function again(): string {
  const set = new WeakSet<Point>();
  const points = [new Point(0), new Point(1), new Point(2)];
  let count = 0;
  for (let i = 0; i < 500; i++) {
    const point = points[i % 3]!;
    count += set.add(point).has(point) ? 1 : 0;
    count += set.delete(point) ? 1 : 0;
    count += set.has(point) ? 1 : 0;
  }
  return `${count}`;
}

function sets(): string {
  const point = new Point(1);
  const set = new WeakSet<Key>([point, plain]);
  const added = [0];
  const out = [set.has(point), set.has(plain), set.has(added), set.add(added) === set, set.has(added)];
  out.push(set.delete(plain), set.has(plain), set.delete(plain));
  return out.join();
}

function references(): string {
  const point = new Point(5);
  const one = adder(4);
  const list = [3];
  const out = [new WeakRef(point).deref() === point, new WeakRef(point).deref()?.x, new WeakRef(one).deref()?.()];
  out.push(new WeakRef(plain).deref() === plain, new WeakRef(list).deref()?.[0]);
  const wide: WeakRef<object> = new WeakRef<object>(point);
  out.push(wide.deref() === point);
  return out.join();
}

function names(): string {
  const registry = new FinalizationRegistry<number>(() => {});
  const [map, set, ref] = [new WeakMap<Point, number>(), new WeakSet<Point>(), new WeakRef(new Point(0))];
  return [map, set, ref, registry].map((one) => one[Symbol.toStringTag]).join();
}

function registries(): string {
  const registry = new FinalizationRegistry<unknown>(() => {});
  const [target, token] = [new Point(1), {}];
  registry.register(target, "one", token);
  registry.register(target, "two", token);
  registry.register(target, "three", target);
  registry.register(target, "four");
  registry.register(plain, "five", plain);
  const out: unknown[] = [registry.unregister(token), registry.unregister(token), registry.unregister(target)];
  out.push(registry.unregister(plain), registry.unregister(adder(1)));
  try {
    registry.register(target, target);
  } catch (error) {
    out.push(error instanceof TypeError);
  }
  return out.join();
}

/** An `unknown` that is not `null` nor `undefined` goes where a target does, also when it is no object. */
function primitives(): string {
  const given: unknown[] = [1, "a", true, { a: 1 }, [1], undefined];
  const taken = given.map((value) => {
    if (value === null || value === undefined) {
      return "none";
    }
    try {
      return new WeakRef(value).deref() === value ? "kept" : "lost";
    } catch (error) {
      return error instanceof TypeError ? "TypeError" : "other";
    }
  });
  return taken.join();
}

export function run(): string {
  return [kinds(), changes(), many(), again(), sets(), references(), names(), registries(), primitives()].join("\n");
}
