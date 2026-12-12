import 'dart:async';
import 'dart:convert';

import 'package:dag_data/dag_data.dart';
import 'package:dag_domain/dag_domain.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

/// The DAG WebSocket client without a socket: the test feeds controller messages through [onMessage].
class _OfflineDagWs extends DagWebSocketClient {
  _OfflineDagWs() : super(const DagBlockMapper(), 'ws://unused/ws/dag');

  @override
  void connectToNode(String nodeId) {}
}

/// What the controller's `GET /api/v1/nodes/{id}/dag` returns (the node's GetBlockDagInfo).
Map<String, dynamic> _dagInfo(List<String> tips, int daa, int blockCount) => {
  'tip_hashes': tips,
  'sink_hash': tips.first,
  'pruning_point_hash': 'pp',
  'virtual_daa_score': daa,
  'block_count': blockCount,
  'difficulty': 1.0,
};

Map<String, dynamic> _blockAdded(String hash, int daa, List<String> parents) =>
    {
      'type': 'BlockAdded',
      'data': {
        'hash': hash,
        'daa_score': daa,
        'blue_score': daa,
        'blue_work': '0',
        'parent_hashes': parents,
        'timestamp': 0,
      },
    };

void main() {
  late Map<String, dynamic> nodeInfo;
  late int infoGets;
  late _OfflineDagWs ws;
  late DagRepositoryImpl repo;
  late List<DagState> states;
  late StreamSubscription<DagState> sub;

  setUp(() async {
    nodeInfo = _dagInfo(['t1'], 100, 10);
    infoGets = 0;
    final client = MockClient((request) async {
      if (request.url.path == '/api/v1/nodes/n1/dag') {
        infoGets++;
        return http.Response(json.encode(nodeInfo), 200);
      }
      if (request.url.path == '/api/v1/nodes/n1/dag/blocks') {
        return http.Response(json.encode({'blocks': []}), 200);
      }
      return http.Response('not found', 404);
    });
    const mapper = DagBlockMapper();
    ws = _OfflineDagWs();
    repo = DagRepositoryImpl(
      DagApiClient(client, mapper, DagStateMapper(mapper), 'http://ctl'),
      ws,
      DagBlockCache(),
      dagInfoRefreshInterval: const Duration(milliseconds: 100),
    );
    states = [];
    sub = repo.watchDagState().listen(states.add);
    await repo.connect('n1');
    await Future<void>.delayed(Duration.zero);
  });

  tearDown(() async {
    await sub.cancel();
    repo.dispose();
  });

  test(
    'the header DAA and tips come from the node, not from the block events',
    () async {
      expect(infoGets, 1);
      expect(states.last.virtualDaaScore, const DaaScore(100));
      expect(states.last.tipHashes, const [BlockHash('t1')]);

      // The node moved on; its tips are not what the block events alone would suggest.
      nodeInfo = _dagInfo(['t3', 't4'], 105, 14);
      ws.onMessage(_blockAdded('b1', 101, ['t1']));

      await Future<void>.delayed(const Duration(milliseconds: 50));

      // The state the block itself produced: the block is in the window, but tips and DAA are not derived from it.
      final onBlock = states.firstWhere((s) => s.blocks.containsKey('b1'));
      expect(onBlock.tipHashes, const [BlockHash('t1')]);
      expect(onBlock.virtualDaaScore, const DaaScore(100));
      expect(onBlock.blockCount, 10);

      // Then the node's own values.
      expect(infoGets, 2);
      expect(states.last.tipHashes, const [BlockHash('t3'), BlockHash('t4')]);
      expect(states.last.virtualDaaScore, const DaaScore(105));
      expect(states.last.blockCount, 14);
      expect(states.last.blocks.containsKey('b1'), isTrue);

      // A chain change refreshes too.
      nodeInfo = _dagInfo(['t5'], 107, 16);
      ws.onMessage({
        'type': 'VirtualChainChanged',
        'data': {
          'removed': <String>[],
          'added': ['t5'],
        },
      });
      await Future<void>.delayed(const Duration(milliseconds: 250));
      expect(infoGets, 3);
      expect(states.last.tipHashes, const [BlockHash('t5')]);
      expect(states.last.virtualDaaScore, const DaaScore(107));
    },
  );

  test('a burst of events costs at most one DAG info GET per interval', () async {
    // 50 events, one every 10 ms, over half a second (100 ms interval in this test).
    for (var i = 0; i < 50; i++) {
      ws.onMessage(_blockAdded('b$i', 101 + i, const []));
      await Future<void>.delayed(const Duration(milliseconds: 10));
    }
    await Future<void>.delayed(const Duration(milliseconds: 250));
    final gets = infoGets - 1; // minus the GET of connect
    expect(gets, inInclusiveRange(3, 8));
    // Quiet afterwards: no polling without events.
    await Future<void>.delayed(const Duration(milliseconds: 300));
    expect(infoGets - 1, gets);
  });

  test('a failed refresh keeps the last values the node reported', () async {
    nodeInfo = {'error': 'node unreachable'};
    ws.onMessage(_blockAdded('b1', 101, ['t1']));
    await Future<void>.delayed(const Duration(milliseconds: 50));
    expect(infoGets, 2);
    expect(states.last.tipHashes, const [BlockHash('t1')]);
    expect(states.last.virtualDaaScore, const DaaScore(100));
  });
}
