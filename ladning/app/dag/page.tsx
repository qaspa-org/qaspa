import type { Metadata } from "next";
import { LiveDagPage } from "../../src/features/live-dag/interface/live-dag-panel";
import "../../src/features/marketing/interface/components/home-landing.css";
const title = "Live BlockDAG | Qaspa";
const description = "Follow live blocks and transactions on the Qaspa public Testnet.";
export const metadata: Metadata = {
  title,
  description,
  alternates: { canonical: "https://qaspa.tech/dag/" },
  openGraph: { title, description, siteName: "Qaspa", type: "website", url: "https://qaspa.tech/dag/", images: [{ url: "https://testnet-explorer.qaspa.tech/social-explorer-v2.jpg", width: 1200, height: 630, alt: "Qaspa Explorer: Follow the live BlockDAG" }] },
  twitter: { card: "summary_large_image", title, description, images: ["https://testnet-explorer.qaspa.tech/social-explorer-v2.jpg"] },
};
export default function Page(): React.ReactElement { return <LiveDagPage/>; }
