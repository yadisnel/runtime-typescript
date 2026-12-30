import type { Metadata } from "next";
import Link from "next/link";
import type { ReactNode } from "react";
import "./globals.css";

export const metadata: Metadata = {
  title: { default: "Notes", template: "%s | Notes" },
  description: "What you write down",
};

export default function RootLayout({ children }: { children: ReactNode }) {
  return (
    <html lang="en">
      <body className="page">
        <nav>
          <Link href="/" prefetch={false}>Notes</Link>
        </nav>
        {children}
      </body>
    </html>
  );
}
