// milestone: M0
interface Options {
  port: number;
  host: string;
}

const defaults: Options = { port: 80, host: "localhost" };
const overrides = { port: 8080 };
const merged: Options = { ...defaults, ...overrides };
console.log(merged.port);
console.log(Object.assign({}, overrides).port);
