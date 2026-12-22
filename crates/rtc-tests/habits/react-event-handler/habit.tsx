import React from "react";

export function Save(props: { save: () => void }) {
  return <button onClick={props.save}>Save</button>;
}
