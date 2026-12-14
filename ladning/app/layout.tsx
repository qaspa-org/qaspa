import type { Metadata, Viewport } from "next";
import localFont from "next/font/local";
import { SiteHeader } from "../src/features/site-chrome/interface/components/site-header";
import { SiteFooter } from "../src/features/site-chrome/interface/components/site-footer";
import { themeInitScript } from "../src/features/site-chrome/application/theme-init-script";
import { homeSeoDescription } from "../src/features/marketing/interface/components/home-page";
import "./globals.css";

export const metadata: Metadata = {
  applicationName: "Qaspa",
  title: "Qaspa | The new era of quantum-resistant money",
  description: homeSeoDescription,
  keywords: ["Qaspa", "post-quantum digital cash", "ML-DSA", "proof of work", "blockDAG", "self-custody"],
  openGraph: { title: "Qaspa | The new era of quantum-resistant money", description: homeSeoDescription, siteName: "Qaspa", type: "website" },
  twitter: { card: "summary", title: "Qaspa | The new era of quantum-resistant money", description: homeSeoDescription },
  icons: { icon: "/icon.svg" },
};
export const viewport: Viewport = { width: "device-width", initialScale: 1 };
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
        <SiteHeader />
        {children}
        <SiteFooter />
      </body>
    </html>
  );
}
