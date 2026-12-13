import { windowHeights, type DagSnapshot } from "../domain/snapshot";
import type { Block } from "../../../../vendor/kgi/src/model/Block";
import type { BlocksAndEdgesAndHeightGroups } from "../../../../vendor/kgi/src/model/BlocksAndEdgesAndHeightGroups";

// KGI consumes numeric, presentation-local slots and stable sprite IDs.
// DAA stays exact bigint. Local height follows the original KGI parent rule.
export class KgiProjection {
    private genesis: string | null = null;
    private ids = new Map<string, number>();
    private heights = new Map<string, number>();
    private nextId = 1;

    project(snapshot: DagSnapshot): BlocksAndEdgesAndHeightGroups {
        if (this.genesis !== snapshot.genesis) {
            this.genesis = snapshot.genesis;
            this.ids.clear();
            this.heights.clear();
        }
        const ranks = windowHeights(snapshot.blocks);
        const groups = new Map<number, typeof snapshot.blocks[number][]>();
        const anchors: number[] = [];
        for (const block of snapshot.blocks) {
            const rank = ranks.get(block.hash)!;
            const group = groups.get(rank) ?? [];
            group.push(block);
            groups.set(rank, group);
            const previous = this.heights.get(block.hash);
            if (previous !== undefined) anchors.push(previous - rank);
        }
        // Align the bounded local ranks to the prior visible window where
        // possible. Evicted parents can change relative ranks; never let
        // a child share or precede its visible parent's column.
        const offset = anchors.length ? Math.max(0, ...anchors) : 64;
        const nextHeights = new Map<string, number>();
        const nextIds = new Map<string, number>();
        const blocks: Block[] = [];
        const heightGroups = [...groups.keys()].sort((a,b) => a-b).map(rank => {
            const height = offset + rank;
            const group = groups.get(rank)!.sort((a,b) => a.hash.localeCompare(b.hash));
            for (let i=0; i<group.length; i++) {
                const block = group[i];
                const id = this.ids.get(block.hash) ?? this.nextId++;
                nextIds.set(block.hash, id);
                nextHeights.set(block.hash, height);
                blocks.push({
                    id, blockHash:block.hash, timestamp:Number(block.timestampMs),
                    parentIds:[], height, daaScore:BigInt(block.daaScore), heightGroupIndex:i,
                    selectedParentId:null, color:"gray", isInVirtualSelectedParentChain:false,
                    mergeSetRedIds:[], mergeSetBlueIds:[],
                });
            }
            return {height,size:group.length};
        });
        const byHash = new Map(blocks.map(block => [block.blockHash,block]));
        const original = new Map(snapshot.blocks.map(block => [block.hash,block]));
        const edges = blocks.flatMap(child => {
            return [...original.get(child.blockHash)!.parents].sort().flatMap(hash => {
                const parent = byHash.get(hash);
                if (!parent) return [];
                child.parentIds.push(parent.id);
                return [{fromBlockId:child.id,toBlockId:parent.id,
                    fromHeight:child.height,toHeight:parent.height,
                    fromHeightGroupIndex:child.heightGroupIndex,toHeightGroupIndex:parent.heightGroupIndex}];
            });
        });
        this.ids=nextIds;
        this.heights=nextHeights;
        return {blocks,edges,heightGroups};
    }
}
