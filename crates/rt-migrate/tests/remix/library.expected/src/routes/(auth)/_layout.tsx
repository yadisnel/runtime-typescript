import type { JSX } from "rt:ui";

export default function Auth({ children }: { children: JSX.Element }): JSX.Element {
  return (
    <div className="narrow">
      {children}
    </div>
  );
}
