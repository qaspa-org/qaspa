import 'dart:convert';

import 'package:admin_data/admin_data.dart';
import 'package:admin_domain/admin_domain.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

// Shape of services/api/cmd/api/ready.go.
const _notReady = {
  'status': 'not_ready',
  'checks': {
    'database': 'ok',
    'schema': 'ok',
    'index_progress': 'ok',
    'chain': 'ok',
    'node_chain': 'ok',
    'freshness': 'stale',
    'capabilities': 'ok',
  },
  'coverage': {
    'network_name': 'qaspa-pq-devnet-1',
    'cursor': 'abc',
    'cursor_daa_score': 1000,
    'node_virtual_daa_score': 1250,
    'history_from_genesis': true,
    'history_start_hash': 'gen',
  },
};

// The node is down (services/explorer/app/utils/indexState.test.ts nodeDown): the indexer records the acceptance gap
// source_unavailable (SourceFollower) and the API cannot read the node's DAA score.
ServicesReady _nodeDown([
  String incompleteReason = 'source_unavailable',
  Map<String, String> extra = const {},
  bool withCursorDaa = true,
]) => ServicesReady.fromJson({
  'status': 'not_ready',
  'checks': {
    'database': 'ok',
    'schema': 'ok',
    'index_progress': incompleteReason.isNotEmpty ? 'incomplete_history' : 'ok',
    'chain': 'ok',
    'node_chain': 'unverified',
    'freshness': 'unknown',
    'capabilities': incompleteReason.isNotEmpty ? 'incomplete' : 'ok',
    ...extra,
  },
  'coverage': {
    'history_from_genesis': true,
    'cursor': 'c0ffee',
    if (withCursorDaa) 'cursor_daa_score': 4321,
    'network_name': 'kaspa-devnet',
    if (incompleteReason.isNotEmpty) 'incomplete_reason': incompleteReason,
  },
});

const _nodeDownText =
    'Node unavailable — indexing is paused. Showing data indexed up to DAA 4321; '
    'it resumes automatically when the node returns.';
const _incomplete = 'Index acceptance history is incomplete.';
const _unverified = 'Chain could not be verified.';
const _stale = 'Index and node are not at a consistent checkpoint.';

void main() {
  group('node unavailable', () {
    test('names a stopped node instead of incomplete history', () {
      final indexerLost = _nodeDown();
      expect(indexerLost.isNodeUnavailable, isTrue);
      expect(indexerLost.summary, _nodeDownText);
      // the API lost the node before the indexer recorded the gap
      final apiLost = _nodeDown('');
      expect(apiLost.isNodeUnavailable, isTrue);
      expect(apiLost.summary, _nodeDownText);
      // the indexer lost the node, the API still reaches it
      final apiReaches = _nodeDown('source_unavailable', {
        'node_chain': 'ok',
        'freshness': 'ok',
      });
      expect(apiReaches.isNodeUnavailable, isTrue);
      expect(apiReaches.summary, _nodeDownText);
    });

    test('says what is indexed even without a cursor DAA score', () {
      for (final reason in ['source_unavailable', '']) {
        expect(
          _nodeDown(reason, const {}, false).summary,
          'Node unavailable — indexing is paused. Showing data indexed so far; '
          'it resumes automatically when the node returns.',
        );
      }
    });

    test("keeps every other failure's own reading while the node is down", () {
      String s(String reason, [Map<String, String> extra = const {}]) =>
          _nodeDown(reason, extra).summary;
      expect(
        s('source_unavailable', {'database': 'unavailable'}),
        'Indexer database unavailable.',
      );
      expect(
        s('source_unavailable', {'chain': 'wrong_chain'}),
        'Index belongs to a different chain.',
      );
      // a pruned index (history not from genesis) is incomplete history, node or not
      expect(s('source_unavailable', {'chain': 'unverified'}), _incomplete);
      expect(s('', {'chain': 'unverified'}), _incomplete);
      // a real coverage gap next to the outage, or another source reason, stays incomplete history
      expect(s('source_unavailable,mapper_gap'), _incomplete);
      expect(s('source_lagging'), _incomplete);
      expect(s('source_wrong_chain'), _incomplete);
      expect(s('source_history_unavailable'), _incomplete);
      // claims or metadata that do not hold are not explained away by the outage
      expect(
        s('source_unavailable', {'capabilities': 'malformed'}),
        _incomplete,
      );
      expect(
        s('source_unavailable', {'capabilities': 'inconsistent'}),
        _incomplete,
      );
      expect(
        s('source_unavailable', {'coverage': 'inconsistent'}),
        _incomplete,
      );
      expect(s('', {'schema': 'outdated'}), _unverified);
      expect(
        s('', {'chain': 'unconfigured', 'node_chain': 'unconfigured'}),
        _unverified,
      );
      // an index that never started is not "paused"
      expect(s('', {'index_progress': 'not_started'}), _unverified);
      // a reachable node: stale or behind keeps its message
      expect(s('', {'node_chain': 'ok', 'freshness': 'stale'}), _stale);
      expect(
        s('', {'node_chain': 'ok', 'freshness': 'node_behind_index'}),
        _stale,
      );
      for (final extra in [
        {'database': 'unavailable'},
        {'chain': 'wrong_chain'},
        {'coverage': 'inconsistent'},
        {'capabilities': 'malformed'},
      ]) {
        expect(
          _nodeDown('source_unavailable', extra).isNodeUnavailable,
          isFalse,
        );
      }
    });

    test('a ready index is never node unavailable', () {
      final ready = ServicesReady.fromJson({
        'status': 'ready',
        'checks': {
          'chain': 'ok',
          'index_progress': 'ok',
          'node_chain': 'unverified',
          'freshness': 'unknown',
        },
        'coverage': <String, dynamic>{},
      });
      expect(ready.isNodeUnavailable, isFalse);
      expect(ready.summary, 'Index ready for the expected chain.');
    });
  });

  test('a 503 /ready body is parsed, not treated as an outage', () async {
    final repo = HttpServicesReadyRepository(
      baseUrl: 'http://127.0.0.1:8080',
      client: MockClient((req) async {
        expect(req.method, 'GET');
        expect(req.url.toString(), 'http://127.0.0.1:8080/ready');
        return http.Response(jsonEncode(_notReady), 503);
      }),
    );

    final ready = await repo.getReady();

    expect(ready.isReady, isFalse);
    expect(ready.checks['freshness'], 'stale');
    expect(ready.checks.length, 7);
    expect(ready.networkName, 'qaspa-pq-devnet-1');
    expect(ready.daaLag, 250);
    expect(ready.historyFromGenesis, isTrue);
    expect(ready.summary, 'Index and node are not at a consistent checkpoint.');
  });

  test('ready status and missing coverage fields', () {
    final ready = ServicesReady.fromJson({
      'status': 'ready',
      'checks': {'database': 'ok'},
      'coverage': <String, dynamic>{},
    });
    expect(ready.isReady, isTrue);
    expect(ready.daaLag, isNull);
    expect(ready.summary, 'Index ready for the expected chain.');
  });

  test('incomplete history from genesis is not called a pruned start', () {
    final ready = ServicesReady.fromJson({
      'status': 'not_ready',
      'checks': {'index_progress': 'incomplete_history', 'chain': 'ok'},
      'coverage': {
        'history_from_genesis': true,
        'incomplete_reason': 'missing_accepting_block',
      },
    });
    expect(ready.summary, 'Index acceptance history is incomplete.');
    expect(ready.incompleteReason, 'missing_accepting_block');
  });

  test('HTTP status and readiness body must agree', () async {
    for (final (code, status) in [
      (503, 'ready'),
      (200, 'not_ready'),
      (200, 'unknown'),
    ]) {
      final repo = HttpServicesReadyRepository(
        baseUrl: 'http://127.0.0.1:8080',
        client: MockClient(
          (_) async => http.Response(jsonEncode({'status': status}), code),
        ),
      );
      await expectLater(
        repo.getReady(),
        throwsA(
          isA<NetworkException>().having(
            (e) => e.statusCode,
            'statusCode',
            code,
          ),
        ),
      );
    }
  });

  test('a 200 ready response is accepted', () async {
    final repo = HttpServicesReadyRepository(
      baseUrl: 'http://127.0.0.1:8080',
      client: MockClient(
        (_) async => http.Response(jsonEncode({'status': 'ready'}), 200),
      ),
    );
    expect((await repo.getReady()).isReady, isTrue);
  });

  test('other HTTP errors are reported as failures', () async {
    final repo = HttpServicesReadyRepository(
      baseUrl: 'http://127.0.0.1:8080',
      client: MockClient((_) async => http.Response('boom', 500)),
    );
    await expectLater(repo.getReady(), throwsA(isA<NetworkException>()));
  });

  test('the controller proxy error is part of the failure', () async {
    final repo = HttpServicesReadyRepository(
      baseUrl: 'http://127.0.0.1:8090/api/v1/services',
      client: MockClient((req) async {
        expect(
          req.url.toString(),
          'http://127.0.0.1:8090/api/v1/services/ready',
        );
        return http.Response(
          '{"error":"http://127.0.0.1:8080/ready: connection refused"}',
          502,
        );
      }),
    );
    await expectLater(
      repo.getReady(),
      throwsA(
        isA<NetworkException>()
            .having((e) => e.statusCode, 'statusCode', 502)
            .having(
              (e) => e.message,
              'message',
              contains('8080/ready: connection refused'),
            ),
      ),
    );
  });

  test(
    'watch-only API client refuses POST and DELETE before sending',
    () async {
      var sent = 0;
      final client = AdminApiClient(
        baseUrl: 'http://127.0.0.1:8090',
        client: MockClient((_) async {
          sent++;
          return http.Response('{}', 200);
        }),
      )..watchOnly = true;
      await expectLater(
        client.post('/api/v1/nodes/n1/stop'),
        throwsA(isA<OperationException>()),
      );
      await expectLater(
        client.delete('/api/v1/miners/m1'),
        throwsA(isA<OperationException>()),
      );
      expect(sent, 0);
    },
  );
}
