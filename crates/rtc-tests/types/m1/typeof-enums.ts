// `typeof` of the member of an enum is that of its value.
enum Level {
  Low,
  High = 5,
}
enum Mixed {
  One = 1,
  Two = "two",
}

export function pick(value: string | Level | boolean, mixed: Mixed): void {
  if (typeof value === "number") {
    const level: Level = value;
    const wrong: string = value;
  }
  if (typeof value !== "number") {
    const level: Level = value;
  }
  if (typeof value === "object") {
    const none: never = value;
  }
  if (typeof mixed === "string") {
    const two: Mixed.Two = mixed;
    const one: Mixed.One = mixed;
  }
}
