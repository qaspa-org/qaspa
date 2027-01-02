import type { Metadata, Viewport } from "next";
import localFont from "next/font/local";
import Script from "next/script";
import { themeInitScript } from "../src/features/site-chrome/application/theme-init-script";
import { homeSeoDescription } from "../src/features/marketing/interface/components/home-page";
import { googleAnalyticsScript } from "../src/features/site-analytics/google-analytics";
import "./globals.css";

export const metadata: Metadata = {
  metadataBase: new URL("https://qaspa.tech"),
  applicationName: "Qaspa",
  title: "Qaspa | The new era of quantum-resistant money",
  description: homeSeoDescription,
  keywords: ["Qaspa", "post-quantum digital cash", "ML-DSA", "proof of work", "blockDAG", "self-custody"],
  openGraph: { title: "Qaspa | The new era of quantum-resistant money", description: homeSeoDescription, siteName: "Qaspa", type: "website" },
  twitter: { card: "summary", title: "Qaspa | The new era of quantum-resistant money", description: homeSeoDescription },
  icons: { icon: "/icon.svg" },
};
export const viewport: Viewport = {
  width: "device-width",
  initialScale: 1,
  themeColor: [
    { media: "(prefers-color-scheme: dark)", color: "#0a0a0f" },
    { media: "(prefers-color-scheme: light)", color: "#f7fbff" },
  ],
};
const bricolage = localFont({
  src: "../src/features/site-identity/interface/fonts/bricolage-grotesque-latin-variable.woff2",
  weight: "200 800", style: "normal", variable: "--font-sans", display: "swap",
});
const jetBrainsMono = localFont({
  src: "../src/features/site-identity/interface/fonts/jetbrains-mono-latin-variable.woff2",
  weight: "400 700", style: "normal", variable: "--font-mono", display: "swap",
});

export default function RootLayout({ children }: Readonly<{ children: React.ReactNode }>): React.ReactElement {
  return (
    <html lang="en" data-theme="dark" className={`${bricolage.variable} ${jetBrainsMono.variable}`} suppressHydrationWarning>
      <head><script dangerouslySetInnerHTML={{ __html: themeInitScript }} /></head>
      <body>
        <a href="#content" className="sr-only rounded-lg border border-cyan-300/40 bg-slate-950 px-3 py-2 text-cyan-50 focus:not-sr-only focus:fixed focus:left-4 focus:top-4 focus:z-50">Skip to content</a>
        {children}
        <Script id="qaspa-google-analytics" strategy="afterInteractive">{googleAnalyticsScript}</Script>
      </body>
    </html>
  );
}
