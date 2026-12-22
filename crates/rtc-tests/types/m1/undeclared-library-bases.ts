// An interface takes the members of a type of the library, declared for the checker or not.
interface Init extends RequestInit {
  timeout?: number;
}
declare function send(url: string, init?: Init): void;
send("/", { method: "POST", headers: { accept: "text/plain" }, timeout: 1 });
declare const init: Init;
export const method: string | undefined = init.method;

interface Failure extends Error {
  status: number;
}
declare const failure: Failure;
export const text: string = failure.message;
export const status: string = failure.status;

// The members an interface adds to `Function` are still required.
interface Callback extends Function {
  tag: number;
}
declare function register(callback: Callback): void;
register(() => {});
