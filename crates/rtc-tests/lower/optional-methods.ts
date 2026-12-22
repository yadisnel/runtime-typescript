// An optional method that a class declares and does not have, called through the class, a base and an interface.
interface Closable {
  close?(): number;
}

abstract class Source {
  abstract next(): number;
  close?(): number;

  finish(): number {
    return this.close?.() ?? -1;
  }
}

class Plain extends Source {
  override next(): number {
    return 1;
  }
}

class Careful extends Source {
  override next(): number {
    return 2;
  }

  override close(): number {
    return 20;
  }
}

function closed(source: Closable): number {
  return source.close?.() ?? -2;
}

export function called(): string {
  const sources: Source[] = [new Plain(), new Careful()];
  return sources.map((source) => `${source.close?.()} ${source.finish()} ${closed(source)}`).join();
}

export function known(): string {
  return `${new Plain().close?.()} ${closed(new Plain())} ${closed(new Careful())} ${closed({})}`;
}

export function read(): string {
  const plain: Source = new Plain();
  const careful: Source = new Careful();
  return `${plain.close === undefined} ${careful.close === undefined}`;
}

export function run(): string {
  return [called(), known(), read()].join("\n");
}
