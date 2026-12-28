import { withSocialMeta } from "../utils/seo";
import { STAGE_A_PRIVACY } from "../utils/qaspa";
import { useQuery } from "@tanstack/react-query";
import { Link } from "react-router";

import ErrorMessage from "../ErrorMessage";
import LoadingMessage from "../LoadingMessage";
import { getBlockViewTags } from "../api/qaspa-api-client";
import { StealthOutputCard } from "../components/stealth";
import FooterHelper from "../layout/FooterHelper";
import type { Route } from "./+types/blockstealth";

export async function loader({ params }: Route.LoaderArgs) {
  if (!STAGE_A_PRIVACY) throw new Response("Not Found", { status: 404 }); // Stage A only
  const blockId = params.blockId;
  return { blockId };
}

export function meta({ params }: Route.MetaArgs) {
  return withSocialMeta([
    { title: `Stealth Outputs in Block ${params.blockId?.slice(0, 8)}... | Qaspa Explorer` },
    {
      name: "description",
      content: "View stealth outputs in a Qaspa block. Privacy-preserving outputs with view tags.",
    },
    { name: "keywords", content: "Qaspa, stealth, privacy, view tag, block explorer" },
  ]);
}

export default function BlockStealthRoute({ loaderData }: Route.ComponentProps) {
  const { blockId } = loaderData;

  const {
    data,
    isLoading,
    error,
  } = useQuery({
    queryKey: ["block-view-tags", blockId],
    queryFn: () => getBlockViewTags(blockId),
    enabled: !!blockId,
  });

  if (isLoading) {
    return <LoadingMessage>Loading stealth outputs</LoadingMessage>;
  }

  if (error) {
    return (
      <ErrorMessage>
        Failed to load stealth outputs for block
        <span className="text-gray-500"> {blockId}</span>
      </ErrorMessage>
    );
  }

  return (
    <div className="w-full flex flex-col pt-4">
      <div className="flex flex-col bg-white p-4 rounded-xl shadow-md">
        <div className="flex items-center gap-3 mb-4">
          <h1 className="text-2xl font-bold">Stealth Outputs</h1>
          <span className="px-3 py-1 rounded-full text-sm bg-purple-100 text-purple-700">
            {data?.total_count ?? 0} outputs
          </span>
        </div>

        <div className="mb-4 p-3 bg-gray-50 rounded-lg">
          <div className="flex flex-col gap-2">
            <div>
              <span className="text-gray-500 text-sm">Block Hash:</span>
              <Link
                to={`/blocks/${blockId}`}
                className="ml-2 font-mono text-sm text-primary hover:underline break-all"
              >
                {blockId}
              </Link>
            </div>
            {data?.block_daa_score !== undefined && (
              <div>
                <span className="text-gray-500 text-sm">DAA Score:</span>
                <span className="ml-2 font-mono text-sm">
                  {data.block_daa_score.toLocaleString()}
                </span>
              </div>
            )}
          </div>
        </div>

        {!data?.outputs?.length ? (
          <div className="text-center py-8 text-gray-500">
            <p className="text-lg mb-2">No stealth outputs in this block</p>
            <p className="text-sm">
              Stealth outputs are privacy-preserving payments that cannot be linked
              to a public address.
            </p>
          </div>
        ) : (
          <div className="space-y-3">
            {data.outputs.map((output, index) => (
              <StealthOutputCard
                key={`${output.transaction_id}-${output.output_index}`}
                output={output}
                showBlockInfo={false}
                showTxLink={true}
              />
            ))}
          </div>
        )}
      </div>

      <div className="mt-6 p-4 bg-purple-50 rounded-lg border border-purple-200">
        <h3 className="font-semibold text-purple-800 mb-2">About Stealth Outputs</h3>
        <p className="text-sm text-purple-700">
          Stealth outputs provide receiver privacy by generating one-time addresses
          for each payment. Only the recipient with the corresponding scan key can
          identify their incoming transactions. The view tag (0-255) allows for
          efficient scanning without revealing payment details.
        </p>
      </div>

      <FooterHelper>
        Stealth outputs use cryptographic techniques to ensure transaction privacy.
        The view tag enables efficient scanning while keeping payment details confidential.
      </FooterHelper>
    </div>
  );
}
