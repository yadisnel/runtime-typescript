// The forms of an island: they have the elements that `std/ui/form.tsx` writes on the server, in the same order.
import { attributeOf } from "./attributes.ts";
import { createContext, useContext } from "./context.ts";
import { CSRF_FIELD, token } from "./csrf.ts";
import { type DomElement, type DomForm, type DomText, self } from "./dom.ts";
import {
  attribute,
  type AttributeValue,
  child,
  close,
  COMMENT,
  component,
  type Element,
  element,
  fixed,
  open,
  type Place,
  write,
} from "./elements.ts";
import { type Action, FnError, FormAction, type Refused, sendForm } from "./fn.ts";
import { leftBy } from "./left.ts";
import { effect, signal } from "./signals.ts";
import { isSent, results, watch } from "./status.ts";

const FORM_FIELD = "rt-form";
const SECRET_FIELD = "rt-secret";
const PASSWORD = "password";
/** What is not an attribute of the element, or has code of its own. */
const FORM_OWN = ["action", "children"];
const FIELD_OWN = [
  "label",
  "children",
  "id",
  "value",
  "checked",
  "aria-describedby",
  "aria-invalid",
];
const STATE = ["value", "checked"];

export interface FormProps {
  readonly action: Action<unknown, unknown>;
  readonly id?: string;
  readonly children?: Element;
  readonly [name: string]: unknown;
}

export interface FieldProps {
  readonly name: string;
  readonly label: string;
  readonly id?: string;
  readonly type?: string;
  readonly children?: Element;
  readonly [name: string]: unknown;
}

/** What a `Field` knows of the form around it. */
interface Around {
  readonly hasResult: boolean;
  readonly failure: () => Refused | null;
}

const FORM = createContext<Around>({ hasResult: true, failure: () => null });
/** Counts the fields that the server did not write. */
let made = 0;

function refusedIn(value: unknown): Refused | null {
  const given = value as Refused | null | undefined;
  return given?.ok === false && given.fieldErrors instanceof Map ? given : null;
}

/** What the person sees of a call that failed. */
function failed(error: unknown): Refused {
  const fields = error instanceof FnError ? error.fields : undefined;
  const { "": whole, ...own } = fields ?? { "": [String((error as Error).message)] };
  return {
    ok: false,
    fieldErrors: new Map(Object.entries(own)),
    formError: whole?.join("\n"),
    values: new Map(),
  };
}

/** Whether the browser has to send the form of `event`: to another window, or to where its button says. */
function isOfBrowser(form: DomElement, event: Event): boolean {
  const button = (event as SubmitEvent).submitter as DomElement | null;
  const target = button?.getAttribute("formtarget") ?? form.getAttribute("target") ?? "";
  return target !== "" && target !== "_self" || button?.hasAttribute("formaction") === true;
}

function hidden(to: Place, name: string, value: string): void {
  const input = open(to, "input");
  fixed(input, "type", "hidden");
  fixed(input, "name", name);
  fixed(input, "value", value);
}

/** Leaves what the server wrote until the end of the value that `to` is in. */
function skip(to: Place): void {
  let depth = 0;
  while (to.next !== null) {
    const data = to.next.nodeType === COMMENT ? (to.next as DomText).data : "";
    if (data === "]" && depth === 0) {
      return;
    }
    depth += data === "[" ? 1 : data === "]" ? -1 : 0;
    to.next = to.next.nextSibling;
  }
}

/** Writes `put` between the marks of a value that never changes. */
function value(to: Place, put: (() => void) | null): void {
  to.mark("[");
  put?.();
  to.mark("]");
}

/** Gives the attributes of `props` that are not in `own` to the element of `place`. */
function attributes(
  place: Place,
  props: { readonly [name: string]: unknown },
  own: string[],
): void {
  for (const name of Object.keys(props)) {
    if (!own.includes(name)) {
      attributeOf(place, name, () => props[name]);
    }
  }
}

/** One element inside another whose content is `read`. */
function around(tag: string, name: string, about: string, read: () => Element): Element {
  return element((to) => {
    const inside = open(to, tag);
    fixed(inside, name, about);
    child(inside, read);
    close(inside);
  });
}

/**
 * Sends its fields to `action`, one submission at a time, and gives what was wrong with them to each `Field`. A handler
 * that cancels the event sends them itself. When all is right the fields are as at the beginning.
 */
export function Form(props: FormProps): Element {
  const { action, id } = props;
  const hasResult = action instanceof FormAction;
  const left = leftBy(action.url);
  const isOwn = hasResult && left !== null && left.form === (id ?? null);
  const [failure, setFailure] = signal(isOwn ? refusedIn(action.valueOf$(left.text)) : null);
  watch();
  return element((to) => {
    const form = open(to, "form");
    const node = form.parent as DomElement;
    results.set(node, (result) => setFailure(refusedIn(result)));
    // It is before the handlers of the program, which do not hear of a second submission.
    node.addEventListener("submit", (event) => {
      if (isSent(node)) {
        event.preventDefault();
        event.stopImmediatePropagation();
      }
    });
    attributes(form, props, FORM_OWN);
    // After those handlers, which may have cancelled the event.
    node.addEventListener("submit", (event) => {
      if (event.defaultPrevented || isOfBrowser(node, event)) {
        return;
      }
      event.preventDefault();
      const data = new self.FormData(node, (event as SubmitEvent).submitter);
      sendForm(action, data).then(
        ({ value, isGone }) => {
          const refused = refusedIn(value);
          setFailure(refused);
          if (!isGone && refused === null) {
            (node as DomForm).reset();
          }
        },
        (error) => setFailure(failed(error)),
      );
    });
    fixed(form, "method", "post");
    fixed(form, "action", action.url);
    // The server knows whether the action asks for the token; one that does not leaves it out.
    value(form, () => form.isWritten ? skip(form) : hidden(form, CSRF_FIELD, token()));
    value(form, hasResult && id !== undefined ? () => hidden(form, FORM_FIELD, id) : null);
    child(form, () => {
      const error = failure()?.formError;
      return error === undefined ? null : around("p", "role", "alert", () => error);
    });
    component(form, () => FORM.Provider({
      value: { hasResult, failure },
      get children(): Element {
        return props.children;
      },
    }));
    close(form);
  });
}

/** The attributes that tell what the person wrote. The first time they may have written already. */
function state(input: Place, props: FieldProps): void {
  for (const name of STATE.filter((one) => one in props)) {
    let isKept = input.isWritten;
    effect(() => {
      const now = props[name] as AttributeValue;
      if (!isKept) {
        write(input.parent as DomElement, name, now);
      }
      isKept = false;
    });
  }
}

/** An input with its label, its help and what is wrong with it. */
export function Field(props: FieldProps): Element {
  const { hasResult, failure } = useContext(FORM);
  const errors = (): readonly string[] => failure()?.fieldErrors.get(props.name) ?? [];
  return element((to) => {
    const label = open(to, "label");
    const known = props.id ?? (label.parent as DomElement).getAttribute("for");
    made += 1;
    const id = known ?? `rt-field-b${made}`;
    const [help, wrong] = [`${id}-help`, `${id}-errors`];
    const hasHelp = (): boolean => props.children !== undefined && props.children !== null;
    fixed(label, "for", id);
    child(label, () => props.label);
    close(label);
    const input = open(to, "input");
    attributes(input, props, FIELD_OWN);
    state(input, props);
    attribute(input, "aria-describedby", () => {
      const own = props["aria-describedby"] as string | undefined;
      const about = [own ?? "", hasHelp() ? help : "", errors().length > 0 ? wrong : ""];
      return about.filter((one) => one !== "").join(" ") || null;
    });
    attribute(input, "aria-invalid", () =>
      errors().length > 0 ? "true" : props["aria-invalid"] as AttributeValue);
    fixed(input, "id", id);
    const isSecret = hasResult && props.type === PASSWORD;
    value(to, isSecret ? () => hidden(to, SECRET_FIELD, props.name) : null);
    child(to, () => hasHelp() ? around("div", "id", help, () => props.children) : null);
    child(to, () => {
      const all = errors();
      return all.length === 0 ? null : around("ul", "id", wrong, () => all.map(item));
    });
  });
}

function item(error: string): Element {
  return element((to) => {
    const inside = open(to, "li");
    child(inside, () => error);
    close(inside);
  });
}
