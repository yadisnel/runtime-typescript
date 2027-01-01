// milestone: M0
interface Options {
  port: number;
  host: string;
}

const defaults: Options = { port: 80, host: "localhost" };
const overrides = { port: 8080 };
Object.assign(defaults, overrides);
console.log(defaults.port);
console.log(Object.assign({}, ...[overrides]));
const wider: { port: number | string } = { port: "http" };
console.log(Object.assign({}, defaults, wider).port);
