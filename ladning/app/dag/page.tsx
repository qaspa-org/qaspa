import type { Metadata } from "next";
import { LiveDagPage } from "../../src/features/live-dag/interface/live-dag-panel";
import "../../src/features/marketing/interface/components/home-landing.css";
export const metadata: Metadata = { title:"Live BlockDAG | Qaspa", description:"Qaspa DevNet live BlockDAG" };
export default function Page(): React.ReactElement { return <LiveDagPage/>; }
