export interface Request {
  readonly url: string;
  readonly method: string;
}
export interface Ctx {
  readonly req: Request;
  readonly method: string;
  readonly params: { id: string };
  waitUntil(p: Promise<unknown>): void;
}
type Action<I, O> = (ctx: Ctx, input: I) => Promise<O>;
export function action<I, O>(f: Action<I, O>, _options?: { csrf?: boolean }): Action<I, O> {
  return f;
}
