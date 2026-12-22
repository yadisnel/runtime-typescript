// What a function returns keeps its literals where the context expects them, in a block as in an expression.
type Colour = "red" | "blue";
type Step = { kind: "next"; count: number } | { kind: "stop" };
export const arrow: () => Colour = () => "red";
export const block: () => Colour = () => {
  return "red";
};
export const either: (flag: boolean) => Colour = (flag) => {
  if (flag) {
    return "red";
  }
  return "blue";
};
export const later: () => Promise<Colour> = async () => {
  return "red";
};
export const soon: () => Promise<Colour> = async () => "blue";
export const step: (count: number) => Step = (count) => {
  return count > 0 ? { kind: "next", count } : { kind: "stop" };
};
export const list: () => Colour[] = () => {
  return ["red", "blue"];
};
export const wrong: () => Colour = () => {
  return "green";
};
export const wrongLater: () => Promise<Colour> = async () => {
  return "green";
};
declare function run<T extends string>(work: () => T): T;
export const ran: Colour = run(() => {
  return "red";
});
declare function start<T>(work: () => Promise<T>): Promise<T>;
export const started: Promise<Colour> = start(async () => {
  return "red";
});
declare function each(work: (item: number) => Colour): void;
each((item) => {
  return item > 1 ? "red" : "blue";
});
each(function (item) {
  return item > 1 ? "red" : "green";
});
const free = () => {
  return "red";
};
export const freed: Colour = free();
