import type { Metadata } from "next";
import { HomePage, homeSeoDescription } from "../src/features/marketing/interface/components/home-page";
import { SiteHeader } from "../src/features/site-chrome/interface/components/site-header";
import { SiteFooter } from "../src/features/site-chrome/interface/components/site-footer";

export const metadata: Metadata = {
  alternates: { canonical: "https://qaspa.tech/" },
  openGraph: { title: "Qaspa | The new era of quantum-resistant money", description: homeSeoDescription, siteName: "Qaspa", type: "website", url: "https://qaspa.tech/", images: ["/quantum-guard.webp"] },
  twitter: { card: "summary_large_image", title: "Qaspa | The new era of quantum-resistant money", description: homeSeoDescription, images: ["/quantum-guard.webp"] },
};

export default function Page(): React.ReactElement {
  return <><SiteHeader/><HomePage/><SiteFooter/></>;
}
