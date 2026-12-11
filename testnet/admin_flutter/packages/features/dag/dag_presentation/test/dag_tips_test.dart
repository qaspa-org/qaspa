import 'package:dag_domain/dag_domain.dart';
import 'package:flutter_test/flutter_test.dart';

DagBlock _block(String hash, int daa, {List<String> parents = const []}) =>
    DagBlock(
      hash: BlockHash(hash),
      daaScore: DaaScore(daa),
      blueScore: BlueScore(daa),
      blueWork: BlueWork.empty,
      parentHashes: [for (final p in parents) BlockHash(p)],
      timestamp: DateTime.utc(2026),
    );

Map<String, DagBlock> _kept(List<DagBlock> blocks) => {
  for (final b in blocks) b.hash.value: b,
};

void main() {
  test('a new block replaces its parents as tips', () {
    final a = _block('a', 1);
    final b = _block('b', 1);
    final c = _block('c', 2, parents: ['a', 'b']);
    final tips = advanceTips(
      const [BlockHash('a'), BlockHash('b')],
      c,
      _kept([a, b, c]),
    );
    expect(tips, [const BlockHash('c')]);
  });

  test(
    'tips evicted from the bounded cache are dropped, so tips stay bounded',
    () {
      // The cache keeps only the last blocks; a long linear stream used to leave
      // every evicted ancestor in the tip list when a parent was missing.
      var tips = <BlockHash>[];
      final kept = <String, DagBlock>{};
      for (var i = 0; i < 50; i++) {
        // Every other block names a parent that was never seen (gap in the stream).
        final parent = i.isEven ? 'missing$i' : 'n${i - 1}';
        final block = _block('n$i', i, parents: [parent]);
        kept[block.hash.value] = block;
        if (kept.length > 5) kept.remove(kept.keys.first);
        tips = advanceTips(tips, block, kept);
      }
      expect(tips.length, lessThanOrEqualTo(kept.length));
      expect(tips, contains(const BlockHash('n49')));
      for (final tip in tips) {
        expect(kept.containsKey(tip.value), isTrue);
      }
    },
  );

  test('a tip whose child arrived earlier is not a tip', () {
    final child = _block('child', 3, parents: ['late']);
    final late = _block('late', 2);
    final tips = advanceTips(
      const [BlockHash('child')],
      late,
      _kept([child, late]),
    );
    expect(tips, [const BlockHash('child')]);
  });

  test(
    'the virtual DAA score follows the newest block and never goes back',
    () {
      var daa = DaaScore.zero;
      for (final score in [5, 9, 7, 12]) {
        daa = advanceDaa(daa, _block('x$score', score));
      }
      expect(daa, const DaaScore(12));
    },
  );
}
