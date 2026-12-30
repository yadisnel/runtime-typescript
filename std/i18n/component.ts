// The messages in the components of a page (049 FR-001).
import { requestOfComponent } from "../ui/component.ts";
import type { KeyOf, Messages } from "./messages.ts";
import { locale } from "./request.ts";

/**
 * The texts in the locale of the page of a component. A component asks for them before its first `await`: after it, or
 * out of a component, it throws `ERR_UI_CONTEXT`.
 * @example
 * ```tsx
 * import { renderToString } from "rt:ui";
 * const messages = defineMessages({ hello: "Hello {name}" }, { es: { hello: "Hola {name}" } });
 * const Greeting = (props: { name: string }) => <p>{useT(messages)("hello", { name: props.name })}</p>;
 * console.log(await renderToString(<Greeting name="Ada" />)); // <p>Hello Ada</p>
 * ```
 */
export function useT<M>(messages: Messages<M>): (key: KeyOf<M>, vars?: object) => string {
  const tag = locale(requestOfComponent() ?? undefined);
  return (key, vars) => messages.t(key, vars, tag);
}
