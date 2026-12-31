# Contract: forms and optimistic UI

Exports of `rt:ui` and `rt:http` for forms.

### `useActionState`

```ts
function useActionState<I, O, S>(action: Action<I, O>, initial: S, reduce?: (state: S, result: O) => S): [state: () => S, submit: (input: I | FormData) => Promise<void>, pending: () => boolean];
```

Island hook with the semantics of React's `useActionState`: the state after each submission, pending flag, and the same state returned when the form was posted without JavaScript.

Without `reduce` the state is the last result. Submissions go one after another, in the order of the calls, and each `reduce`
gets the state that the one before left. When one fails, its promise and those of the submissions that wait behind it are
rejected with that error, and the state stays. The ones that are called after the failure go in their order, and do not
wait for the rejected ones. `pending` is true until the last one ends.

When the browser sent the form without JavaScript, the first state is `reduce(initial, result)` with what the action left, on
the server and in the browser. Only a `formAction` leaves a result, and every `useActionState` of that action in the page gets
it. A component that the island adds later starts with `initial`.

An action that redirects ends when the next page is there: until then `pending` is true, here and in `useAction`. The promise of
the call does not settle. An action that makes the page old asks again for its loaders, and the islands keep their state.

### `useOptimistic`

```ts
function useOptimistic<S, A>(state: () => S, apply: (state: S, change: A) => S): [optimistic: () => S, add: (change: A) => void];
```

Shows a change at once; when the action settles, the real state replaces it; on error the change is rolled back.

The action of a change is the first one that is called after `add` in the same handler. When none is, it is the one that is
under way, and without any the change goes away at once. The change stays until the queries that the action makes old
have their new outputs.

### `useFormStatus`

```ts
function useFormStatus(): { pending: () => boolean; data: () => FormData | null; method: () => string };
```

Status of the enclosing `Form`, for submit buttons.

The form is the one around the component in the page, which may be outside its island. It is pending from its `submit` event
until another page comes, or, when the handler of the event cancels it and calls an action, until that call ends. One
whose answer goes to another window, by the `target` of the form or the `formtarget` of its button, is not pending, nor
is one with the method `dialog`. While nothing is sent, `data` gives `null` and `method` an empty text.

A `Form` of an island ignores its `submit` event while the one before is on its way, and its handlers do not hear of it.
When no handler cancels the event, `Form` calls its action with the fields: its `Field`s have the errors, every
`useActionState` of the action has the result, and the form is reset when all went well. The error of a call that fails is
shown as `formError`, or by its fields. The browser sends a form whose `target` is another window, and one whose button has
`formAction`.

### `ActionResult`

```ts
type ActionResult<O> = { ok: true; value: O } | { ok: false; fieldErrors: HashMap<string, string[]>; formError?: string | undefined; values: HashMap<string, string> };
```

What a form action returns to the page: validation errors keyed by field with the submitted values, so the form re-renders filled in.

### `formAction`

```ts
function formAction<I, O>(f: (ctx: Ctx, input: I) => Promise<O>, options?: FormActionOptions): FormAction<I, O>;
interface FormActionOptions { invalidates?: AnyQuery[] | "page"; secrets?: string[] }
```

An action that validates its input from form fields and returns `ActionResult` instead of throwing on validation errors.
An `FnError` under 500 that `f` throws becomes a result too: its fields go to `fieldErrors`, and the message of one without
fields to `formError`. Any other error is thrown. It always asks for the CSRF token.

`values` has no field of `secrets`, none whose name has `passw` or `pwd` in it, and none that a field `rt-secret` of the
form names; `Field` adds that one for `type="password"`.

### `FormAction.prototype.call`

```ts
call(ctx: Ctx, input: I | FormData): Promise<ActionResult<O>>;
```

Calls it in the server, without a request. A `FormData` is checked as the one of a browser, and what is wrong in it is in
the result. An object is taken as its type says: `validate` of `rt:validate` checks one that comes from outside.

### `FormAction.prototype.resultOf`

```ts
resultOf(ctx: Ctx): ActionResult<O> | undefined;
```

What the action left for the page of `ctx`, which only the first call gets. A page with a `Form` needs it for the value of
a form that went well: `Form` takes the result of one that failed, unless the page has taken it before.

### `Form state without JavaScript`

```ts
POST of a form → 303 to the page with a sealed one-time flash cookie
```

When JavaScript is off, the action result (errors and submitted values, never secrets or passwords) travels in a sealed flash cookie of at most 4 KiB, read once by the next render of the page
within a minute. When the values do not fit, the errors go alone; when these do not either, the first one goes as
`formError`. An output that does not fit is left out. The secret `RT_SECRET` seals it, the same in every replica; a program
without it uses a random one until it ends.

### `Field`

```ts
function Field(props: { name: string; label: string } & JSX.InputHTMLAttributes): JSX.Element;
```

A labelled input wired to `ActionResult`: shows its errors with `aria-invalid` and `aria-describedby`, keeps its value after a failed submission.
In an island the errors are also those of the `formAction` that a handler of the `submit` event calls, and what the person wrote
stays in the `input`. Every other attribute goes to the `input`. What the person wrote takes the place of `value`, and what they chose that of
`checked`. What is inside `Field` goes after the `input` as its help.

The result comes from the `Form` around it, which shows `formError` in a `<p role="alert">` before what it has inside. When a
page has several forms of the same action, give each one an `id`: the result goes to the form that was sent, whose `id`
travels in the field `rt-form`. Those without an `id` all show the result of any of them.

### `uploadProgress`

```ts
function uploadProgress(form: () => HTMLFormElement | null): () => { loaded: i64; total: i64 } | null;
```

Upload progress of a multipart submission from an island: that of the `FormData` that a handler of the `submit` event of `form`
gives to an action, in bytes. It is `null` before the first bytes go and once the action has answered, on the server, and while `form` gives `null`.
