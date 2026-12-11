# Contract: forms and optimistic UI

Exports of `rt:ui` and `rt:http` for forms.

### `useActionState`

```ts
function useActionState<I, O, S>(action: Action<I, O>, initial: S, reduce?: (state: S, result: O) => S): [state: () => S, submit: (input: I | FormData) => Promise<void>, pending: () => boolean];
```

Island hook with the semantics of React's `useActionState`: the state after each submission, pending flag, and the same state returned when the form was posted without JavaScript (FR-014).

### `useOptimistic`

```ts
function useOptimistic<S, A>(state: () => S, apply: (state: S, change: A) => S): [optimistic: () => S, add: (change: A) => void];
```

Shows a change at once; when the action settles, the real state replaces it; on error the change is rolled back.

### `useFormStatus`

```ts
function useFormStatus(): { pending: () => boolean; data: () => FormData | null; method: () => string };
```

Status of the enclosing `Form`, for submit buttons.

### `ActionResult`

```ts
type ActionResult<O> = { ok: true; value: O } | { ok: false; fieldErrors: Partial<Record<string, string[]>>; formError?: string; values: Record<string, string> };
```

What a form action returns to the page: validation errors keyed by field with the submitted values, so the form re-renders filled in.

### `formAction`

```ts
function formAction<I, O>(f: (ctx: Ctx, input: I) => Promise<O>, options?: ActionOptions): Action<I | FormData, ActionResult<O>>;
```

An action that validates its input from form fields (048) and returns `ActionResult` instead of throwing on validation errors.

### `Form state without JavaScript`

```ts
POST of a form → 303 to the page with a sealed one-time flash cookie
```

When JavaScript is off, the action result (errors and submitted values, never secrets or passwords) travels in a sealed flash cookie of at most 4 KiB, read once by the next render of the page.

### `Field`

```ts
function Field(props: { name: string; label: string; type?: string; required?: boolean; children?: JSX.Element }): JSX.Element;
```

A labelled input wired to `ActionResult`: shows its errors with `aria-invalid` and `aria-describedby`, keeps its value after a failed submission.

### `uploadProgress`

```ts
function uploadProgress(form: () => HTMLFormElement): () => { loaded: i64; total: i64 } | null;
```

Upload progress of a multipart submission from an island.
