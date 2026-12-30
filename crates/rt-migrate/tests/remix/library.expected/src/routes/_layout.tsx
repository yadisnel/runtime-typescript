import type { Metadata } from "rt:http";
import type { JSX } from "rt:ui";
import "../app/styles/app.css";

export const metadata: Metadata = {
  title: "The library",
  description: "Books to borrow",
  openGraph: { title: "The library" },
};

export default function App({ children }: { children: JSX.Element }): JSX.Element {
  return (
    <html lang="en">
      <head>
        <meta charset="utf-8" />
        <link rel="preconnect" href="https://fonts.example.com" />
      </head>
      <body>
        {children}
      </body>
    </html>
  );
}
