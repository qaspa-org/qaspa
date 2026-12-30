import type { Metadata } from "next";
import { HomePage, homeSeoDescription } from "../src/features/marketing/interface/components/home-page";
import { SiteHeader } from "../src/features/site-chrome/interface/components/site-header";
import { SiteFooter } from "../src/features/site-chrome/interface/components/site-footer";

export const metadata: Metadata = {
  alternates: { canonical: "https://qaspa.tech/" },
  openGraph: { title: "Qaspa | The new era of quantum-resistant money", description: homeSeoDescription, siteName: "Qaspa", type: "website", url: "https://qaspa.tech/", images: [{ url: "https://qaspa.tech/social-qaspa-v2.jpg", width: 1200, height: 630, alt: "Qaspa: Money built for the quantum era" }] },
  twitter: { card: "summary_large_image", title: "Qaspa | The new era of quantum-resistant money", description: homeSeoDescription, images: ["https://qaspa.tech/social-qaspa-v2.jpg"] },
};

export default function Page(): React.ReactElement {
  return <><SiteHeader/><HomePage/><SiteFooter/></>;
}
