import type { Route } from "./+types/root";
import ErrorMessage from "./ErrorMessage";
import IconMessageBox from "./IconMessageBox";
import { IndexStatus } from "./IndexStatus";
import "./app.css";
import ErrorIcon from "./assets/error.svg";
import Info from "./assets/info.svg";
import Footer from "./footer/Footer";
import Header from "./header/Header";
import MainBox from "./layout/MainBox";
import { withSocialMeta } from "./utils/seo";
import { QUERY_DEFAULTS } from "./utils/indexState";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import React, { useState } from "react";
import { isRouteErrorResponse, Links, Meta, Outlet, Scripts, ScrollRestoration, useLocation } from "react-router";

export const links: Route.LinksFunction = () => [
  { rel: "preconnect", href: "https://fonts.googleapis.com" },
  {
    rel: "preconnect",
    href: "https://fonts.gstatic.com",
    crossOrigin: "anonymous",
  },
  {
    rel: "stylesheet",
    href: "https://fonts.googleapis.com/css2?family=Rubik:wght@400;500;700&display=swap",
  },
];

export const meta: Route.MetaFunction = () => withSocialMeta([
  { title: "Qaspa Explorer" },
  { name: "description", content: "Explore Qaspa blocks, transactions and network statistics." },
]);

export function Layout({ children }: { children: React.ReactNode }) {
  const [expanded, setExpanded] = useState(false);
  const fullDag = /^\/dag\/?$/.test(useLocation().pathname);

  return (
    <html lang="en">
      <head>
        <meta charSet="utf-8" />
        <meta name="viewport" content="width=device-width, initial-scale=1" />
        <link href="https://fonts.googleapis.com/css2?family=Rubik:wght@400;500;700&display=swap" rel="stylesheet" />
        <link
          href="https://fonts.googleapis.com/css2?family=Roboto+Mono:wght@400;500;700&display=swap"
          rel="stylesheet"
        />
        <link rel="icon" href="/favicon.ico?v=qaspa" sizes="any" />
        <link rel="icon" href="/icon.svg" type="image/svg+xml" />
        <link rel="apple-touch-icon" href="/apple-touch-icon.png" />
        <meta property="og:site_name" content="Qaspa Explorer" />
        <meta property="og:type" content="website" />
        <meta property="og:image" content="https://testnet-explorer.qaspa.tech/social-explorer-v2.jpg" />
        <meta property="og:image:width" content="1200" />
        <meta property="og:image:height" content="630" />
        <meta property="og:image:alt" content="Qaspa Explorer: Follow the live BlockDAG" />
        <meta name="twitter:card" content="summary_large_image" />
        <meta name="twitter:image" content="https://testnet-explorer.qaspa.tech/social-explorer-v2.jpg" />
        <meta name="theme-color" content="#0b1a24" />
        <Meta />
        <Links />
      </head>
      <body>
        <div className="flex h-screen w-full flex-col items-center justify-start text-base transition-colors dark:text-gray-100">
          <QueryClientProvider client={queryClient}>
            {fullDag ? children : <>
            <Header expanded={expanded} setExpanded={setExpanded} />
            <IndexStatus />
            {!expanded && (
              <>
                <div className="flex w-full max-w-[1600px] grow flex-col items-center justify-start gap-y-2 py-2 sm:px-2">
                  {children}
                </div>
                <Footer />
              </>
            )}
            </>}
          </QueryClientProvider>
        </div>
        <ScrollRestoration />
        <Scripts />
      </body>
    </html>
  );
}

const queryClient = new QueryClient({ defaultOptions: QUERY_DEFAULTS });

export function ErrorBoundary({ error }: Route.ErrorBoundaryProps) {
  const description = (
    <div className="grid w-full grid-cols-1 gap-x-18 gap-y-2 rounded-4xl bg-white p-4 text-left text-nowrap text-black sm:grid-cols-[auto_1fr] sm:p-8">
      {isRouteErrorResponse(error) && (
        <>
          <FieldName name="Error status" />
          <FieldValue value={`${error.status} ${error.statusText}`} />
          <FieldName name="Error data" />
          <FieldValue value={error.data} />
        </>
      )}
      {error instanceof Error && (
        <>
          <FieldName name="Error message" />
          <FieldValue value={error.message} />
          <FieldName name="Error stack" />
          <FieldValue value={error.stack} />
        </>
      )}
    </div>
  );

  return <IconMessageBox icon="error" title="Error occured" description={description} />;
}

export default function App() {
  return <Outlet />;
}

const FieldName = ({ name }: { name: string }) => (
  <div className="flex flex-row items-start fill-gray-500 text-gray-500 sm:col-start-1">
    <div className="flex flex-row items-center">
      <Info className="mr-1 h-4 w-4" />
      <span>{name}</span>
    </div>
  </div>
);

const FieldValue = ({ value }: { value: string | React.ReactNode }) => (
  <span className="overflow-hidden text-wrap">{value}</span>
);
