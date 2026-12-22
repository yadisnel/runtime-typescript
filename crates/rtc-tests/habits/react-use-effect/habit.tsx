import * as React from "react";
import { useLayoutEffect as before } from "react";

export function Clock() {
  React.useEffect(() => {
    console.log("mounted");
  }, []);
  before(() => {});
  return "now";
}
