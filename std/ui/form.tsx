// The forms of the server actions (042, 044 FR-006, FR-014, FR-016). They work without JavaScript: the form has the token
// that its action asks for, and shows what was wrong with what the person sent before.
import { CSRF_FIELD, formToken } from "../http/fn/csrf.ts";
import { type AnyAction, FORM_FIELD, type FormFailure, SECRET_FIELD } from "../http/fn/function.ts";
import type { Ctx } from "../web/context.ts";
import { createContext, useContext } from "./context.ts";
import { type Element, Html, type Output } from "./html.ts";
import type { JSX } from "./jsx-runtime.ts";
import { BASE_PATH } from "./routes.ts";
import { Script } from "./script.ts";

/** The code of a component that asks for the request when no route renders it. */
const NO_CONTEXT = "ERR_UI_CONTEXT";
const PASSWORD = "password";
/** The inputs that never have again what the person gave. */
const FORGETFUL: readonly string[] = ["file", PASSWORD];
const CHOICES: readonly string[] = ["checkbox", "radio"];
/** The value that a browser sends for a chosen `input` without one. */
const CHOSEN = "on";

/** The attributes of a `Form` and the action that it sends its fields to. */
export interface FormProps extends Omit<JSX.FormHTMLAttributes, "action" | "method"> {
  action: AnyAction;
}

/** What a `Field` knows of the form around it. */
interface Around {
  /** Whether the action takes the fields that are for the library. */
  readonly hasResult: boolean;
  readonly failure: FormFailure | undefined;
}

// A form that the program writes by hand is of a `formAction` too.
const FORM = createContext<Around>({ hasResult: true, failure: undefined });

function ctxOf(to: Output): Ctx {
  const { ctx } = to.page;
  if (ctx === null) {
    const error = new Error(
      "A `Form` goes in the page of a route, which has the request that it asks",
    );
    error.code = NO_CONTEXT;
    throw error;
  }
  return ctx;
}

/** The token of the browser. One without it gets it with the page. */
function Token(): Element {
  return new Html((to) => {
    const { token, script } = formToken(ctxOf(to), to.page.hasBegun);
    to.element(<input type="hidden" name={CSRF_FIELD} value={token} />);
    if (script !== undefined) {
      to.element(<Script>{script}</Script>);
    }
  });
}

/**
 * A form that posts its fields to `action`.
 * @example
 * ```ts
 * import { type Ctx, formAction } from "rt:http";
 * const signUp = formAction(async (_ctx: Ctx, input: { email: string }) => input.email);
 * function Join(rest: Omit<FormProps, "action">) {
 *   return <Form {...rest} action={signUp}><button>Join</button></Form>;
 * }
 * ```
 */
export function Form({ action, children, ...rest }: FormProps): Element {
  return new Html((to) => {
    const hasResult = action.hasResult$;
    const { id } = rest;
    const failure = hasResult ? action.failureOf$(ctxOf(to), id) : undefined;
    const formError = failure?.formError;
    to.element(
      <form {...rest} method="post" action={BASE_PATH + action.url}>
        {action.isProtected$ ? <Token /> : null}
        {
          hasResult && id !== undefined
            ? <input type="hidden" name={FORM_FIELD} value={id} />
            : null
        }
        {formError === undefined ? null : <p role="alert">{formError}</p>}
        <FORM.Provider value={{ hasResult, failure }}>{children}</FORM.Provider>
      </form>,
    );
  });
}

/** The attributes of a `Field`: those of its `input`, with its name and its label. */
export interface FieldProps extends JSX.InputHTMLAttributes {
  name: string;
  label: string;
}

/** What the input has after a form that failed: what the person wrote or chose, in place of what it had at first. */
function again(
  { name, type = "text", value }: FieldProps,
  failure: FormFailure | undefined,
): JSX.InputHTMLAttributes {
  // The values of a form that are too long do not come back.
  if (failure === undefined || failure.values.size === 0 || FORGETFUL.includes(type)) {
    return {};
  }
  const written = failure.values.get(name);
  if (CHOICES.includes(type)) {
    return { checked: written === String(value ?? CHOSEN) };
  }
  return written === undefined ? {} : { value: written };
}

/** What tells a screen reader of the texts with the ids `about`, and whether one says what is wrong. */
function described(about: readonly string[], isWrong: boolean): JSX.InputHTMLAttributes {
  const known = about.filter((one) => one !== "");
  const texts = known.length === 0 ? {} : { "aria-describedby": known.join(" ") };
  return isWrong ? { ...texts, "aria-invalid": "true" } : texts;
}

/**
 * An input with its label, what is wrong with it and, inside, what helps to fill it in.
 * @example
 * ```ts
 * const email: FieldProps = { name: "email", label: "Email", type: "email", required: true };
 * const page = <Field {...email}>We write to you once a month.</Field>;
 * ```
 */
export function Field(props: FieldProps): Element {
  const { hasResult, failure } = useContext(FORM);
  const { label, children, ...rest } = props;
  const errors = failure?.fieldErrors.get(props.name) ?? [];
  return new Html((to) => {
    const id = props.id ?? `rt-field-${to.page.newId()}`;
    const [help, wrong] = [`${id}-help`, `${id}-errors`];
    const hasHelp = children !== undefined && children !== null;
    const isWrong = errors.length > 0;
    const about = [props["aria-describedby"] ?? "", hasHelp ? help : "", isWrong ? wrong : ""];
    to.element(
      <>
        <label for={id}>{label}</label>
        <input {...rest} {...again(props, failure)} {...described(about, isWrong)} id={id} />
        {
          hasResult && props.type === PASSWORD
            ? <input type="hidden" name={SECRET_FIELD} value={props.name} />
            : null
        }
        {hasHelp ? <div id={help}>{children}</div> : null}
        {isWrong ? <ul id={wrong}>{errors.map((error) => <li>{error}</li>)}</ul> : null}
      </>,
    );
  });
}
