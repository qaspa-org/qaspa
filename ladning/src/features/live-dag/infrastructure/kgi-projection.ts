import type { DagSnapshot } from "../domain/snapshot";
import type { Block } from "../../../../vendor/kgi/src/model/Block";
import type { BlocksAndEdgesAndHeightGroups } from "../../../../vendor/kgi/src/model/BlocksAndEdgesAndHeightGroups";

// KGI consumes numeric, presentation-local slots and stable sprite IDs.
// DAA stays exact bigint; slots are compressed groups, not consensus heights.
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
        const groups = new Map<string, typeof snapshot.blocks[number][]>();
        for (const block of snapshot.blocks) {
            const group = groups.get(block.daaScore) ?? [];
            group.push(block);
            groups.set(block.daaScore, group);
        }
        const scores = [...groups.keys()].sort((a, b) => BigInt(a) < BigInt(b) ? -1 : BigInt(a) > BigInt(b) ? 1 : 0);
        const anchor = scores.findIndex(score => this.heights.has(score));
        const start = anchor < 0 ? 64 : Math.max(0, this.heights.get(scores[anchor])! - anchor);
        const nextHeights = new Map<string, number>();
        const nextIds = new Map<string, number>();
        const blocks: Block[] = [];
        const heightGroups = scores.map((score, index) => {
            const height = start + index;
            nextHeights.set(score, height);
            const group = groups.get(score)!.sort((a,b) => a.hash.localeCompare(b.hash));
            for (let i=0; i<group.length; i++) {
                const block = group[i];
                const id = this.ids.get(block.hash) ?? this.nextId++;
                nextIds.set(block.hash, id);
                blocks.push({
                    id, blockHash:block.hash, timestamp:Number(block.timestampMs),
                    parentIds:[], height, daaScore:BigInt(score), heightGroupIndex:i,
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
