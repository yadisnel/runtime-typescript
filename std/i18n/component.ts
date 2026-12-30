// The messages in the components of a page (049 FR-001).
import { requestOfComponent } from "../ui/component.ts";
import type { KeyOf, Messages } from "./messages.ts";
import { locale } from "./request.ts";

export function useT<M>(messages: Messages<M>): (key: KeyOf<M>, vars?: object) => string {
  const tag = locale(requestOfComponent() ?? undefined);
  return (key, vars) => messages.t(key, vars, tag);
}
