import type { AppProps } from "next/app";
import Head from "next/head";
import Link from "next/link";

export default function App({ Component, pageProps }: AppProps) {
  return (
    <>
      <Head>
        <meta name="application-name" content="Journal" />
      </Head>
      <nav>
        <Link href="/">Journal</Link>
        <Link href="/search">Search</Link>
      </nav>
      <Component {...pageProps} />
    </>
  );
}
