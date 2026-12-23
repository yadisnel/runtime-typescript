class Early<K, V> {
  readonly table = new Late<K>();
  readonly held: V[] = [];

  add(k: K): void {
    this.table.add(k);
    this.table.keys.push(k);
  }

  walk(): Walk<K, V> {
    return new Walk(this.table, (place) => this.held[place]!);
  }

  wrong(v: V): void {
    this.table.add(v);
  }
}

class Late<K> {
  readonly keys: K[] = [];

  add(key: K): void {
    this.keys.push(key);
  }
}

class Walk<K, T> {
  constructor(readonly table: Late<K>, readonly read: (place: number) => T) {}
}

export const map = new Early<string, number>();
map.add("a");
map.table.add(1);

class Others {
  readonly inferred = new Pair("a", 1);
  readonly limited = new Limited<number>();
  readonly missing = new Late<Missing>();

  first(): string {
    return this.inferred.first;
  }

  wrong(): string {
    return this.inferred.second;
  }
}

class Pair<A, B> {
  constructor(readonly first: A, readonly second: B) {}
}

class Limited<T extends string> {
  readonly value?: T;
}

export const second: number = new Others().inferred.second;
