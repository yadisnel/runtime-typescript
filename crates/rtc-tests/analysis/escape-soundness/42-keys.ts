// What makes the hash of a key calls the function that it is given and reads the getters of the key. It runs no method of
// the objects that the type of the key admits, so what `put` changes stays in the request; the key and what its getter
// keeps do not.
interface Inside {
  m: number;
}
interface Box {
  n: number;
  inside: Inside | undefined;
}
interface Own {
  hash(secret: number): number;
}
const kept: Inside[] = [];

declare function keyHash<K>(key: K, own: (key: Own, secret: number) => number, secret: number): number;

class Tray {
  put(box: Box): void {
    box.inside = { m: 1 };
  }
}

class Point {
  readonly #at: Inside;
  constructor(at: Inside) {
    this.#at = at;
  }
  get x(): number {
    return kept.push(this.#at);
  }
}

function hashed(key: Own, secret: number): number {
  return key.hash(secret);
}

function hashOf<K>(key: K): number {
  return keyHash(key, hashed, 7);
}

// The server calls it for each request.
export function fetch(): number {
  const box: Box = { n: 1, inside: undefined };
  new Tray().put(box);
  const point: { readonly x: number } = new Point({ m: 2 });
  return hashOf(point) + (box.inside?.m ?? 0);
}
