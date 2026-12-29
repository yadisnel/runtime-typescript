// The contexts (042 FR-001).
import { given } from "./component.ts";
import { Around, type Element, Html } from "./html.ts";

export interface ProviderProps<T> {
  value: T;
  children?: Element;
}

export class Context<T> {
  readonly defaultValue: T;
  /** The component that gives a value to those inside it. */
  readonly Provider: (props: ProviderProps<T>) => Element;

  constructor(defaultValue: T) {
    this.defaultValue = defaultValue;
    this.Provider = (props) => new Html((to) => {
        const content = to.inner(new Around(this, new Given(props.value), to.around));
        content.element(props.children);
        to.join(content);
      });
  }
}

/** A value of a context, which may be `undefined`. */
class Given<T> {
  readonly value: T;

  constructor(value: T) {
    this.value = value;
  }
}

export function createContext<T>(defaultValue: T): Context<T> {
  return new Context(defaultValue);
}

export function useContext<T>(context: Context<T>): T {
  const found = given(context);
  return found instanceof Given ? found.value as T : context.defaultValue;
}
