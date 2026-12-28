import { withSocialMeta } from "../utils/seo";
import { ExplorerFullDag } from "../components/ExplorerLive";

export function meta() {
  return withSocialMeta([
    { title: "Live BlockDAG | Qaspa Explorer" },
    { name: "description", content: "Explore the live Qaspa BlockDAG and recent blocks." },
  ]);
}
export default ExplorerFullDag;
