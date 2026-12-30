import type { NextPageContext } from "next";

function Failed({ statusCode }: { statusCode: number }) {
  return <p>Error {statusCode}</p>;
}

Failed.getInitialProps = ({ res }: NextPageContext) => ({ statusCode: res?.statusCode ?? 500 });

export default Failed;
