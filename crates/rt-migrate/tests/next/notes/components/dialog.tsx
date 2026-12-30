"use client";

import { useRef, useState } from "react";

export function Dialog({ text }: { text: string }) {
  const [open, setOpen] = useState(false);
  if (!open) {
    return <button type="button" onClick={() => setOpen(true)}>Open</button>;
  }
  return <p>{text}</p>;
}

export function Field() {
  const input = useRef<HTMLInputElement>(null);
  return <input ref={input} />;
}
