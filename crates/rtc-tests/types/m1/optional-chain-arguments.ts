// The arguments and the computed key of an optional chain run only when the chain did not stop before them.
declare class Signal {
  readonly reason: Error;
  readonly next: Signal | undefined;
  readonly names: string[];
  on(f: () => void): () => void;
  take(value: unknown): Signal;
}

export function closure(signal?: Signal): Error {
  signal?.on(() => signal.reason);
  return signal.reason;
}

export function direct(signal?: Signal): void {
  signal?.take(signal.reason).take(signal.reason);
  signal?.next?.take(signal.next.reason);
  signal?.next?.take(signal.next.next.reason);
  signal?.names[signal.names.length - 1];
  signal?.names?.[signal.names.length - 1];
}

export function reassigned(signal?: Signal): void {
  signal?.on(() => signal.reason);
  signal = undefined;
}

export function assignedInside(signal: Signal | undefined, other: Signal | undefined): void {
  if (other !== undefined) {
    signal?.take((other = undefined));
    other.reason;
  }
}

export function called(f?: (g: unknown) => void, all?: { f?: (g: unknown) => void }): void {
  f?.(() => f(1));
  all?.f?.(() => all.f);
  all?.f?.(all.f(1));
  f(2);
}
