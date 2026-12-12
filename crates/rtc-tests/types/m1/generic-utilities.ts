declare function present<T>(value: T): NonNullable<T>;
declare function loosen<T>(value: T): Partial<T>;
declare function frozen<T>(value: T): Readonly<T>;
declare function keep<T, K extends keyof T>(value: T, key: K): Pick<T, K>;

declare const maybe: number | undefined;
const sure: number = present(maybe);
const wrong: string = present(maybe);

const loose: { size?: number } = loosen({ size: 1 });
const strict: { size: number } = loosen({ size: 1 });

const fixed = frozen({ size: 1 });
fixed.size = 2;

const picked: { size: number } = keep({ size: 1, name: "a" }, "size");
const missing: { name: string } = keep({ size: 1, name: "a" }, "size");

function defined<T>(value: T): value is NonNullable<T> {
  return value !== undefined && value !== null;
}

export function narrowed(value: number | undefined): number {
  if (defined(value)) {
    return value;
  }
  return 0;
}

export { sure, wrong, loose, strict, picked, missing };
