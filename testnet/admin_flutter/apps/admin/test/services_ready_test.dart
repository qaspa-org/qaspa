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

void main() {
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
          isA<NetworkException>().having((e) => e.statusCode, 'statusCode', code),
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
