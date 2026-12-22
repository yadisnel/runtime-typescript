import { createContext, useContext } from "rt:ui";

const Theme = createContext("light");

export function Label(): string {
  return useContext(Theme);
}
