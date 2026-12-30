// The state of the form around a component (044 FR-015).
import { watchCalls } from "./called.ts";
import { type DomElement, type DomNode, self } from "./dom.ts";
import { host } from "./elements.ts";
import { computed, signal } from "./signals.ts";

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

const [sent, setSent] = signal<readonly Sent[]>([]);
/** The form whose `submit` event is being handled. */
let current: Sent | null = null;
let isWatching = false;

function submitted(event: Event): void {
  const form = event.target as unknown as DomElement;
  const one: Sent = { form, data: new self.FormData(form, (event as SubmitEvent).submitter) };
  current = one;
  setTimeout(() => {
    if (current === one) {
      current = null;
    }
    const target = form.getAttribute("target") ?? "";
    if (!event.defaultPrevented && (target === "" || target === "_self")) {
      // The browser sends it, and another page comes.
      setSent((all) => [...all, one]);
    }
  });
}

function watch(): void {
  if (isWatching) {
    return;
  }
  isWatching = true;
  self.addEventListener("submit", submitted, { capture: true });
  // The browser may show again a page that it left, as it was.
  self.addEventListener("pageshow", () => setSent(() => []));
  watchCalls((ended) => {
    const one = current;
    if (one !== null) {
      setSent((all) => [...all, one]);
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
