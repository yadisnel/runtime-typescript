// What the components of an island call to reach the server functions, on the server: there a query
// is called with the request of the page, and nobody calls an action, sends a form or follows a stream while the page is
// written. `std/ui/client/` has the ones of the browser: `fn.ts`, `optimistic.ts` and `status.ts`.
import { told } from "../lang/native.ts";
import type { Ctx } from "../web/context.ts";
import { requestOfComponent } from "./component.ts";
import { request } from "./navigation.ts";
import { type Resource, resource } from "./resource.ts";

/** An `Action` or a `FormAction` of `rt:http`, whose module a page without actions does not load. */
interface Callable<I, O> {
  readonly kind: "action";
  call(ctx: never, input: I): Promise<O>;
}

/** One that may have left its result for the page. */
interface Leaving<I, O> extends Callable<I, O> {
  left$(ctx: Ctx): { readonly value: O } | undefined;
}

/** A `Query` of `rt:http`. */
interface Asked<I, O> {
  readonly kind: "query";
  call(ctx: Ctx, input: I): Promise<O>;
}

/** A `Stream` of `rt:http`. */
interface Streamed<I, O> {
  readonly kind: "stream";
  values(ctx: never, input: I): AsyncIterable<O>;
}

/** How the calls of an action go. */
export interface ActionState<O> {
  pending: () => boolean;
  error: () => Error | undefined;
  result: () => O | undefined;
}

/** The function that calls an action, and the state of its calls. */
export type ActionCall<I, O> = [call: (input: I) => Promise<O>, state: ActionState<O>];

/** The state of the form around a component. */
export interface FormStatus {
  pending: () => boolean;
  data: () => FormData | null;
  method: () => string;
}

function onlyInBrowser(): never {
  throw new Error("An island calls an action in the browser, and not while the server writes it");
}

/**
 * Calls an action of the server, and tells how its calls go.
 * @example
 * ```ts
 * // src/like.server.ts
 * import { action } from "rt:http";
 * export const like = action((_ctx, post: number) => post + 1);
 * // src/like.tsx
 * import { island } from "rt:ui";
 * import { like } from "./like.server.ts";
 * function Like() {
 *   const [send, { pending, result }] = useAction(like);
 *   return <button disabled={pending()} onClick={() => { void send(1); }}>{result() ?? 0}</button>;
 * }
 * export const LiveLike = island(Like);
 * ```
 */
export function useAction<I, O>(_action: Callable<I, O>): ActionCall<I, O> {
  const call = async (_input: I): Promise<O> => onlyInBrowser();
  return [call, { pending: () => false, error: () => undefined, result: () => undefined }];
}

/**
 * A state that each submission of an action changes. Submissions go one after another. When the browser sent the form
 * without JavaScript, the page has the state after it.
 * @example
 * ```ts
 * // src/add.server.ts
 * import { action } from "rt:http";
 * export const add = action((_ctx, count: number) => count);
 * // src/cart.tsx
 * import { island } from "rt:ui";
 * import { add } from "./add.server.ts";
 * function Cart() {
 *   const [total, submit, pending] = useActionState(add, 0, (sum, count) => sum + count);
 *   return <button disabled={pending()} onClick={() => { void submit(1); }}>{total()}</button>;
 * }
 * export const LiveCart = island(Cart);
 * ```
 */
export function useActionState<I, O, S>(
  action: Leaving<I, O>,
  initial: S,
  reduce: (state: S, result: O) => S = (_, result) => told<O, S>(result),
): [state: () => S, submit: (input: I | FormData) => Promise<void>, pending: () => boolean] {
  const submit = async (_input: I | FormData): Promise<void> => onlyInBrowser();
  const ctx = requestOfComponent();
  const left = ctx === null ? undefined : action.left$(ctx);
  const state = left === undefined ? initial : reduce(initial, left.value);
  return [() => state, submit, () => false];
}

/**
 * A state with the changes that the server has not made yet, which go away when their action ends.
 * @example
 * ```ts
 * // src/save.server.ts
 * import { action } from "rt:http";
 * export const save = action((_ctx, text: string) => text);
 * // src/notes.tsx
 * import { island } from "rt:ui";
 * import { save } from "./save.server.ts";
 * function Notes(props: { notes: string[] }) {
 *   const [shown, add] = useOptimistic(() => props.notes, (all, text: string) => [...all, text]);
 *   const [send] = useAction(save);
 *   const write = (): void => {
 *     add("new");
 *     void send("new");
 *   };
 *   return <button onClick={write}>{shown().length}</button>;
 * }
 * export const LiveNotes = island(Notes);
 * ```
 */
export function useOptimistic<S, A>(state: () => S, _apply: (state: S, change: A) => S): [
  optimistic: () => S,
  add: (change: A) => void,
] {
  return [state, (_change) => onlyInBrowser()];
}

/**
 * The state of the form around the component, such as the one of its button.
 * @example
 * ```ts
 * function Submit() {
 *   const { pending } = useFormStatus();
 *   return <button disabled={pending()}>Send</button>;
 * }
 * ```
 */
export function useFormStatus(): FormStatus {
  return { pending: () => false, data: () => null, method: () => "" };
}

/**
 * The output of a query, which is asked for again when its input changes or an action makes it old.
 * @example
 * ```ts
 * import { query } from "rt:http";
 * const user = query((_ctx, id: number) => ({ id, name: "Ada" }));
 * function Name(props: { id: number }) {
 *   const [data] = useQuery(user, () => props.id);
 *   return <p>{data().name}</p>;
 * }
 * ```
 */
export function useQuery<I, O>(query: Asked<I, O>, input: () => I): Resource<O> {
  const ctx = request();
  return resource(input, (value) => query.call(ctx, value));
}

/**
 * The values of a stream, as they come.
 * @example
 * ```ts
 * import { stream } from "rt:http";
 * const ticks = stream(async function* (_ctx, count: number) {
 *   yield count;
 * });
 * function Ticks() {
 *   const values = useStream(ticks, () => 3);
 *   return <p>{values().length}</p>;
 * }
 * ```
 */
export function useStream<I, O>(_stream: Streamed<I, O>, _input: () => I): () => O[] {
  return () => [];
}

/** How much of a form the server has, in bytes. */
export interface UploadProgress {
  loaded: i64;
  total: i64;
}

/**
 * How much of `form` has gone while an action that got its `FormData` runs, and `null` when none does.
 * @example
 * ```ts
 * import { type JSX } from "rt:ui";
 * import { formAction } from "rt:http";
 * const keep = formAction(async (ctx, _input: { title: string }) => {
 *   const photo = (await ctx.req.formData()).get("photo");
 *   return photo instanceof File ? photo.size : 0;
 * });
 * function Photo() {
 *   const [form, setForm] = signal<HTMLFormElement | null>(null);
 *   const [, submit] = useActionState(keep, null);
 *   const progress = uploadProgress(form);
 *   const send = (event: JSX.FormSubmitEvent): void => {
 *     event.preventDefault();
 *     setForm(event.currentTarget);
 *     void submit(new FormData(event.currentTarget));
 *   };
 *   return (
 *     <Form action={keep} onSubmit={send}>
 *       <Field name="title" label="Title" />
 *       <Field name="photo" label="Photo" type="file" />
 *       <progress value={Number(progress()?.loaded ?? 0)} max={Number(progress()?.total ?? 1)} />
 *     </Form>
 *   );
 * }
 * ```
 */
export function uploadProgress(_form: () => HTMLFormElement | null): () => UploadProgress | null {
  return () => null;
}
