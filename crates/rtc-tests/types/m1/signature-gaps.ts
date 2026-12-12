export interface Maker {
  new (name: string);
  (value: number);
}

function pick([first]?: [string]): string {
  return first ?? "";
}

function load(): Promise<unknown> {
  return import("./missing");
}

export default function (): boolean {
  return true;
}
export type Kind = typeof default;
export { pick, load };
