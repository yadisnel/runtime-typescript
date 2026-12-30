// The contexts in the browser: a value is of the owner of what is inside its provider.
import { type Element, put, View } from "./elements.ts";
import { own, within } from "./signals.ts";

export interface ProviderProps<T> {
  value: T;
  children?: Element;
}

export interface Context<T> {
  readonly defaultValue: T;
  readonly Provider: (props: ProviderProps<T>) => Element;
}

export function createContext<T>(defaultValue: T): Context<T> {
  const context: Context<T> = {
    defaultValue,
    Provider: (props) =>
      new View((to) => within(context, () => props.value, () => put(to, props.children))),
  };
  return context;
}

export function useContext<T>(context: Context<T>): T {
  const read = own().given(context);
  return typeof read === "function" ? (read as () => T)() : context.defaultValue;
}
