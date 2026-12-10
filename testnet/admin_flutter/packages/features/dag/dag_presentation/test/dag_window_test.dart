import 'package:dag_domain/dag_domain.dart';
import 'package:dag_presentation/dag_presentation.dart';
import 'package:flutter_test/flutter_test.dart';

DagBlock _block(int daa, {List<String> parents = const []}) => DagBlock(
      hash: BlockHash('b$daa'),
      daaScore: DaaScore(daa),
      blueScore: BlueScore(daa),
      blueWork: BlueWork.empty,
      parentHashes: [for (final p in parents) BlockHash(p)],
      timestamp: DateTime.utc(2026),
    );

void main() {
  test('a linear chain is trimmed to the newest blocks', () {
    // Every block except the tip is a parent of the next one; the old rule kept all of them.
    final blocks = {
      for (var i = 0; i < 10; i++)
        'b$i': _block(i, parents: i == 0 ? const [] : ['b${i - 1}']),
    };

    final dropped = blocksOutsideWindow(blocks, 4);

    expect(dropped, unorderedEquals(['b0', 'b1', 'b2', 'b3', 'b4', 'b5']));
    final kept = blocks.keys.where((h) => !dropped.contains(h));
    expect(kept, unorderedEquals(['b6', 'b7', 'b8', 'b9']));
  });

  test('nothing is dropped while the window is not full', () {
    final blocks = {for (var i = 0; i < 3; i++) 'b$i': _block(i)};
    expect(blocksOutsideWindow(blocks, 3), isEmpty);
  });

  test('ties on DAA score are broken by hash, so the window is deterministic', () {
    final blocks = {
      'a': _block(5).copyWith(hash: const BlockHash('a')),
      'b': _block(5).copyWith(hash: const BlockHash('b')),
      'c': _block(4).copyWith(hash: const BlockHash('c')),
    };
    expect(blocksOutsideWindow(blocks, 1), unorderedEquals(['b', 'c']));
  });
}
