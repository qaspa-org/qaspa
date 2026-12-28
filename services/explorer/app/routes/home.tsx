import { withSocialMeta } from "../utils/seo";
import Dashboard from "../Dashboard";

export function meta() {
  return withSocialMeta([
    { title: "Qaspa Explorer | Track Blocks & Transactions" },
    {
      name: "description",
      content: "Qaspa Explorer. Track transactions, blocks, miners, and the BlockDAG in real-time.",
    },
    { name: "keywords", content: "Qaspa explorer, blockchain tracker, Qaspa blocks, transactions, miners, DAG" },
  ]);
}

export default function Home() {
  return (
    <div className="flex w-full flex-col gap-y-2 text-base">
      <Dashboard />
    </div>
  );
}
