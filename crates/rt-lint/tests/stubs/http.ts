export interface Request {
  readonly url: string;
  readonly method: string;
}
interface User {
  id: string;
}
export interface Ctx {
  readonly req: Request;
  readonly method: string;
  readonly params: { id: string };
  readonly state: { session: User | null; user: User | null; theme: string };
  readonly auth: { require(): User };
  waitUntil(p: Promise<unknown>): void;
}
type ServerFunction<I, O> = (ctx: Ctx, input: I) => O;
export function action<I, O>(f: ServerFunction<I, O>, _options?: { csrf?: boolean }): ServerFunction<I, O> {
  return f;
}
export function query<I, O>(f: ServerFunction<I, O>): ServerFunction<I, O> {
  return f;
}
export function get(_path: string, handler: (ctx: Ctx) => string): (ctx: Ctx) => string {
  return handler;
}
