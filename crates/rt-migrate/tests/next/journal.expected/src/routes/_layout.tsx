import type { JSX } from "rt:ui";

export default function Document({ children }: { children: JSX.Element }): JSX.Element {
  return (
    <html lang="en">
      <head><meta charset="utf-8" /><meta name="viewport" content="width=device-width" />
        <link rel="icon" href="/icon.png" />
      </head>
      <body className="page">
        {children}
      </body>
    </html>
  );
}
