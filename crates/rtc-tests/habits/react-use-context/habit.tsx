import { createContext, useContext } from "react";

const Theme = createContext("light");

export function Label() {
  return useContext(Theme);
}
