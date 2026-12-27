import type { Metadata } from "next";
import { LiveDagPage } from "../../src/features/live-dag/interface/live-dag-panel";
import "../../src/features/marketing/interface/components/home-landing.css";
const title = "Live BlockDAG | Qaspa";
const description = "Explore the Qaspa development network's live BlockDAG and see how blocks connect.";
export const metadata: Metadata = {
  title,
  description,
  alternates: { canonical: "https://qaspa.tech/dag/" },
  openGraph: { title, description, siteName: "Qaspa", type: "website", url: "https://qaspa.tech/dag/", images: ["/quantum-guard.webp"] },
  twitter: { card: "summary_large_image", title, description, images: ["/quantum-guard.webp"] },
};
export default function Page(): React.ReactElement { return <LiveDagPage/>; }
