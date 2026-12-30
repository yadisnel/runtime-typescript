// The contexts (042 FR-001).
import { retyped } from "../lang/native.ts";
import { Around, around, within } from "./around.ts";
import { given } from "./component.ts";
import { type Element, Html } from "./html.ts";

/** The value that a context has for what is inside its provider. */
export interface ProviderProps<T> {
  value: T;
  children?: Element;
}

/**
 * A value that the elements inside a provider share.
 * @example
 * ```ts
 * const Size: Context<number> = createContext(16);
 * const page = <Size.Provider value={20}>Hello</Size.Provider>;
 * ```
 */
export class Context<T> {
  readonly defaultValue: T;
  /** The component that gives a value to those inside it. */
  readonly Provider: (props: ProviderProps<T>) => Element;

  constructor(defaultValue: T) {
    this.defaultValue = defaultValue;
    this.Provider = (props) => new Html((to) => {
        const inside = new Around(this, new Given(props.value), around());
        within(inside, () => to.element(props.children));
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

/**
 * Makes a value that the elements inside a provider share, without passing it as a property.
 * @example
 * ```ts
 * const Theme = createContext("light");
 * function Button() {
 *   return <button class={useContext(Theme)}>Save</button>;
 * }
 * const page = <Theme.Provider value="dark"><Button /></Theme.Provider>;
 * ```
 */
export function createContext<T>(defaultValue: T): Context<T> {
  return new Context(defaultValue);
}

/**
 * The value of the nearest provider of a context, or its default one.
 * @example
 * ```ts
 * const Language = createContext("en");
 * function Greeting() {
 *   return <p>{useContext(Language) === "es" ? "Hola" : "Hello"}</p>;
 * }
 * ```
 */
export function useContext<T>(context: Context<T>): T {
  const found = given(context);
  return found instanceof Given
    ? retyped<typeof found.value, T>(found.value)
    : context.defaultValue;
}
