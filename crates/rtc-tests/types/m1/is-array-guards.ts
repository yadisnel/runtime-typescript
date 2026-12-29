// `Array.isArray` in a union with another type that an array fits, and array literals written for such a union.
interface Sized {
  length: number;
}

export function withObject(value: string[][] | object): void {
  if (Array.isArray(value)) {
    const wrong: null = value;
  }
}

export function withLength(value: string[] | Sized): void {
  if (Array.isArray(value)) {
    const wrong: null = value;
  }
}

export function withIterable(value: string[] | Iterable<number>): void {
  if (Array.isArray(value)) {
    const wrong: null = value;
    const text: string | undefined = value[0];
  }
}

export function withOptional(value: string[] | { a?: number }): void {
  if (Array.isArray(value)) {
    const text: string | undefined = value[0];
  }
}

export const inObject: string[][] | object = [1, "a"];
export const inIterable: string[] | Iterable<number> = [7];
export const inSized: string[] | Sized = [7];
export const inNamed: string[] | { a: number } = [7];
export const inPlaces: string[] | { toString(): string } = [7];
