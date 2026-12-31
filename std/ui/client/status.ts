// The state of the form around a component.
import { watchCalls } from "./called.ts";
import { type DomElement, type DomNode, self } from "./dom.ts";
import { host } from "./elements.ts";
import { computed, signal, untrack } from "./signals.ts";

/** A form that is on its way to the server. */
interface Sent {
  readonly form: DomElement;
  readonly data: FormData;
}

export interface FormStatus {
  pending: () => boolean;
  data: () => FormData | null;
  method: () => string;
}

/** What gets the value of each call that a form makes when it is sent. */
export const results = new WeakMap<DomElement, (value: unknown) => void>();
const [sent, setSent] = signal<readonly Sent[]>([]);
/** The form whose `submit` event is being handled. */
let current: Sent | null = null;
let isWatching = false;

/** Whether what the browser sends leaves the page here: another window has the answer, or there is none. */
export function isElsewhere(form: DomElement, event: Event): boolean {
  const button = (event as SubmitEvent).submitter as DomElement | null;
  const target = button?.getAttribute("formtarget") ?? form.getAttribute("target") ?? "";
  const method = button?.getAttribute("formmethod") ?? form.getAttribute("method") ?? "";
  return target !== "" && target !== "_self" || method.toLowerCase() === "dialog";
}

function submitted(event: Event): void {
  const form = event.target as unknown as DomElement;
  const one: Sent = { form, data: new self.FormData(form, (event as SubmitEvent).submitter) };
  current = one;
  setTimeout(() => {
    if (current === one) {
      current = null;
    }
    if (!event.defaultPrevented && !isElsewhere(form, event)) {
      // The browser sends it, and another page comes.
      setSent((all) => [...all, one]);
    }
  });
}

/** The form whose `submit` event is being handled. */
export function formNow(): DomElement | null {
  return current?.form ?? null;
}

/** Whether `form` is on its way. */
export function isSent(form: DomElement): boolean {
  return untrack(sent).some((one) => one.form === form);
}

export function watch(): void {
  if (isWatching) {
    return;
  }
  isWatching = true;
  self.addEventListener("submit", submitted, { capture: true });
  // The browser may show again a page that it left, as it was.
  self.addEventListener("pageshow", () => setSent(() => []));
  watchCalls((ended, value) => {
    const one = current;
    if (one !== null) {
      setSent((all) => [...all, one]);
      value.then((given) => results.get(one.form)?.(given));
      ended.then(() => setSent((all) => all.filter((other) => other !== one)));
    }
  });
}

function formOf(node: DomNode | null): DomElement | null {
  return node === null ? null : (node as DomElement).closest("form");
}

export function useFormStatus(): FormStatus {
  watch();
  const place = host();
  const own = computed((): Sent | null => {
    const all = sent();
    const form = all.length === 0 ? null : formOf(place);
    return all.findLast((one) => one.form === form) ?? null;
  });
  return {
    pending: () => own() !== null,
    data: () => own()?.data ?? null,
    method: () => {
      const now = own();
      return now === null ? "" : (now.form.getAttribute("method") ?? "get").toLowerCase();
    },
  };
}
