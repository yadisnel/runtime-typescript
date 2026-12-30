export const order: string[] = [];

/** Notes that the code of a module ran. */
export function loaded(name: string): void {
  order.push(name);
}

loaded("log");
