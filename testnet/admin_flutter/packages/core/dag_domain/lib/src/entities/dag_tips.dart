import 'package:dag_domain/src/value_objects/block_hash.dart';
import 'package:dag_domain/src/value_objects/daa_score.dart';
import 'package:dag_domain/src/entities/dag_block.dart';

/// Tips after [added] arrived, given the blocks currently kept in [blocks].
///
/// The parents of [added] stop being tips and [added] becomes one. A tip is
/// only kept while its block is still in [blocks] and no kept block names it as
/// a parent, so tips evicted from the bounded cache, or superseded by a child
/// that arrived earlier, do not accumulate.
List<BlockHash> advanceTips(
  List<BlockHash> tips,
  DagBlock added,
  Map<String, DagBlock> blocks,
) {
  final referenced = <BlockHash>{
    for (final block in blocks.values)
      if (block.blockType != DagBlockType.virtual) ...block.parentHashes,
  };
  final next = <BlockHash>[
    for (final tip in tips)
      if (!added.parentHashes.contains(tip)) tip,
    if (!tips.contains(added.hash)) added.hash,
  ];
  return [
    for (final tip in next)
      if (blocks.containsKey(tip.value) && !referenced.contains(tip)) tip,
  ];
}

/// The virtual DAA score never moves backwards when a block arrives.
DaaScore advanceDaa(DaaScore current, DagBlock added) =>
    added.daaScore > current ? added.daaScore : current;
