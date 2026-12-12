import 'package:dag_domain/dag_domain.dart';

/// Hashes to drop so that only the newest [maxBlocks] blocks (by DAA score, then hash) stay in the DAG view.
///
/// Edges to a dropped parent are drawn as "missing parent" stubs by the edge painter, so nothing has to be
/// kept for connectivity. Keeping every block that is a parent of another block (the old rule) kept almost
/// the whole DAG, because nearly every non-tip block is someone's parent, so the window never shrank.
List<String> blocksOutsideWindow(Map<String, DagBlock> blocks, int maxBlocks) {
  if (blocks.length <= maxBlocks) return const [];
  final newestFirst = blocks.values.toList()
    ..sort((a, b) {
      final byScore = b.daaScore.value.compareTo(a.daaScore.value);
      return byScore != 0 ? byScore : a.hash.value.compareTo(b.hash.value);
    });
  return [for (final block in newestFirst.skip(maxBlocks)) block.hash.value];
}
