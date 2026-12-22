import React, { useState } from "react";

export function Counter() {
  const [count, setCount] = useState(0);
  const [name] = React.useState("Ada");
  setCount(count + 1);
  return name;
}
