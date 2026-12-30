// What the components of an island call to reach the server functions (043 FR-001), on the server: there nobody calls an
// action or follows a stream while the page is written. `std/ui/client/fn.ts` has the ones of the browser.

/** An `Action` of `rt:http`, whose module a page without actions does not load. */
interface Callable<I, O> {
  readonly kind: "action";
  call(ctx: never, input: I): Promise<O>;
}

/** A `Stream` of `rt:http`. */
interface Streamed<I, O> {
  readonly kind: "stream";
  values(ctx: never, input: I): AsyncIterable<O>;
}

export interface ActionState<O> {
  pending: () => boolean;
  error: () => Error | undefined;
  result: () => O | undefined;
}

export type ActionCall<I, O> = [call: (input: I) => Promise<O>, state: ActionState<O>];

export function useAction<I, O>(_action: Callable<I, O>): ActionCall<I, O> {
  const call = async (_input: I): Promise<O> => {
    throw new Error("An island calls an action in the browser, and not while the server writes it");
  };
  return [call, { pending: () => false, error: () => undefined, result: () => undefined }];
}

export function useStream<I, O>(_stream: Streamed<I, O>, _input: () => I): () => O[] {
  return () => [];
}
