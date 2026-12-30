import type { Metadata } from "rt:http";
import type { JSX } from "rt:ui";
import "../app/globals.css";

export const metadata: Metadata = {
  title: { default: "Notes", template: "%s | Notes" },
  description: "What you write down",
};

export default function RootLayout({ children }: { children: JSX.Element }): JSX.Element {
  return (
    <html lang="en">
      <body className="page">
        <nav>
          <a href="/">Notes</a>
        </nav>
        {children}
      </body>
    </html>
  );
}
