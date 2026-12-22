import { signal } from "rt:ui";

export function Counter(): string {
  const [count, setCount] = signal(0);
  const [name] = signal("Ada");
  setCount(count() + 1);
  return name();
}
