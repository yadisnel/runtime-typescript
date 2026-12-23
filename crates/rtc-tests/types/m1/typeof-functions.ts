// What `typeof` says of a value nothing is known of, and what is known of it after the test (TS2339, 007 T007).

function called(value: unknown): void {
  if (typeof value === "function") {
    value(1, "two");
    value.name;
  }
  value.name;
}
function ofObject(value: object): void {
  if (typeof value === "function") {
    value();
  }
}
function ofAnything(value: {}): void {
  if (typeof value === "function") {
    value(1);
  } else {
    value.size;
  }
}
function named(value: { name: string } | string): string {
  return typeof value === "function" ? value.name : "none";
}
function ofParameter<T>(value: T): void {
  if (typeof value === "function") {
    value(1);
  }
  value.name;
}
function either(value: unknown): number {
  const run = typeof value === "function" ? value : () => 1;
  return run();
}
function ofProperty<T, K extends keyof T>(from: T, key: K): string {
  const value = from[key];
  if (typeof value === "function") {
    value(1);
  }
  if (typeof value === "string") {
    return value;
  }
  switch (typeof value) {
    case "number":
      return value.toFixed(2);
    case "boolean":
      return value;
  }
  if (typeof value === "object" && value !== null && "size" in value) {
    value.size;
  }
  if (value === null || value === undefined) {
    return "nothing";
  }
  const there: {} = value;
  value.size;
  return String(there);
}
function present<T, K extends keyof T>(from: T, key: K): void {
  const value = from[key];
  if (value !== null) {
    const some: {} | undefined = value;
    const there: {} = value;
    void [some, there];
  }
}

export { called, either, named, ofAnything, ofObject, ofParameter, ofProperty, present };

// A function `typeof` finds in a type parameter is not called beside another one (TS2349).
export function made<T>(value: T | (() => T)): T {
  return typeof value === "function" ? value() : value;
}
export function several(value: unknown): unknown {
  const run = typeof value === "function" ? value : (text: string) => text.length;
  return run("one", 2);
}
