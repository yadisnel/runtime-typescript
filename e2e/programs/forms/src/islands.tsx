import {
  Field,
  For,
  Form,
  island,
  type JSX,
  Show,
  signal,
  Suspense,
  uploadProgress,
  useAction,
  useActionState,
  useFormStatus,
  useOptimistic,
  useQuery,
} from "rt:ui";

import { all, comment, echo, keep, leave, signUp } from "./people.server.ts";
import { sample, shown } from "./sample.ts";

function Send(): JSX.Element {
  const { pending, data, method } = useFormStatus();
  const what = (): string => `sends ${String(data()?.get("name"))} with ${method()}`;
  return <button disabled={pending()}>{pending() ? what() : "send"}</button>;
}

/** With `isCalled` its handler calls the action, and without it the `Form` does. */
function SignUpForm(props: { isCalled: boolean }): JSX.Element {
  const [text, submit, pending] = useActionState(signUp, "nobody", (before, result) =>
    result.ok
      ? `${result.value.name} ${result.value.at.getTime()}`
      : `${before} ${result.fieldErrors.size}`);
  const send = async (event: JSX.FormSubmitEvent): Promise<void> => {
    if (props.isCalled) {
      event.preventDefault();
      await submit(new FormData(event.currentTarget));
    }
  };
  return (
    <section>
      <output>{text()}{pending() ? " waits" : ""}</output>
      <Form action={signUp} onSubmit={send} noValidate>
        <Field name="name" label="Name" value="first" />
        <Field name="email" label="Email" type="email">We do not tell it</Field>
        <Field name="password" label="Password" type="password" />
        <Send />
      </Form>
    </section>
  );
}

export const Called = island(SignUpForm);

/** The state of the action in a component that the page of the server does not have. */
function LaterState(): JSX.Element {
  const [text] = useActionState(signUp, "nobody", (_, result) => result.ok ? "somebody" : "wrong");
  return <output id="later">{text()}</output>;
}

function LaterPart(): JSX.Element {
  const [isOpen, setOpen] = signal(false);
  return (
    <p>
      <button id="open" onClick={() => setOpen(true)}>open</button>
      <Show when={isOpen()}><LaterState /></Show>
    </p>
  );
}

export const Later = island(LaterPart);

/** The comments whose calls have ended. */
interface Ends {
  kept: string;
  refused: string;
}

function CommentList(): JSX.Element {
  const [saved] = useQuery(all, () => undefined);
  const [shown, add] = useOptimistic(saved, (now: string[], text: string) =>
    now.includes(text) ? now : [...now, text]);
  const [save] = useAction(comment);
  const [ends, setEnds] = signal<Ends>({ kept: "", refused: "" });
  const write = async (text: string): Promise<void> => {
    add(text);
    try {
      await save(text);
      setEnds((before) => ({ ...before, kept: `${before.kept} ${text}` }));
    } catch {
      setEnds((before) => ({ ...before, refused: `${before.refused} ${text}` }));
    }
  };
  const send = async (event: JSX.FormSubmitEvent): Promise<void> => {
    event.preventDefault();
    const text = new FormData(event.currentTarget).get("text");
    if (typeof text === "string") {
      await write(text);
    }
  };
  return (
    <section>
      <form onSubmit={send}><input id="comment" name="text" aria-label="Comment" /></form>
      <p id="kept">{ends().kept}</p>
      <p id="refused">{ends().refused}</p>
      <ul id="comments">
        <For each={shown()} key={(text) => text}>{(text) => <li>{text}</li>}</For>
      </ul>
    </section>
  );
}

function CommentsPart(): JSX.Element {
  return <Suspense fallback="wait"><CommentList /></Suspense>;
}

export const Comments = island(CommentsPart);

function LeaveButton(): JSX.Element {
  const [go, { pending }] = useAction(leave);
  return <button id="leave" onClick={() => void go(undefined)}>
    {pending() ? "leaves" : "leave"}
  </button>;
}

export const Leave = island(LeaveButton);

function PhotoForm(): JSX.Element {
  const [form, setForm] = signal<HTMLFormElement | null>(null);
  const [size, submit] = useActionState(keep, "none", (before, result) =>
    result.ok ? result.value : before);
  const progress = uploadProgress(form);
  const [most, setMost] = signal("");
  const send = async (event: JSX.FormSubmitEvent): Promise<void> => {
    event.preventDefault();
    setForm(event.currentTarget);
    await submit(new FormData(event.currentTarget));
  };
  const seen = (): string => {
    const now = progress();
    if (now !== null) {
      setMost(now.loaded === now.total && now.total > 0 ? "whole" : "part");
    }
    return now === null ? "nothing" : "something";
  };
  return (
    <section>
      <output id="size">{size()} {seen()} {most()}</output>
      <Form action={keep} onSubmit={send}>
        <Field name="title" label="Title" value="sea" />
        <Field name="photo" label="Photo" type="file" />
        <button id="photo">send</button>
      </Form>
      <Show when={size() !== "none"}>kept</Show>
    </section>
  );
}

export const Photo = island(PhotoForm);

/** Sends a value of each type and shows whether the same comes back. */
function EchoButton(): JSX.Element {
  const [send, { error, result }] = useAction(echo);
  const text = shown(sample(sample()));
  const state = (): string => {
    const now = result();
    return now === undefined
      ? error()?.message ?? "nothing"
      : shown(now) === text
      ? "the same"
      : shown(now);
  };
  return (
    <p>
      <button id="echo" onClick={() => void send({ text, sample: sample(sample()) })}>echo</button>
      <output id="echoed">{state()}</output>
    </p>
  );
}

export const Echo = island(EchoButton);
