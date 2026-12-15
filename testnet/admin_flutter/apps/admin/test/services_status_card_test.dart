import 'dart:convert';

import 'package:admin_data/admin_data.dart';
import 'package:admin_design_system/admin_design_system.dart';
import 'package:admin_domain/admin_domain.dart';
import 'package:dashboard_presentation/dashboard_presentation.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

class _FakeRepo implements ServicesReadyRepository {
  final Future<ServicesReady> Function() _get;
  _FakeRepo(this._get);

  @override
  String get baseUrl => 'http://127.0.0.1:8080';

  @override
  Future<ServicesReady> getReady() => _get();
}

Future<void> _pumpCard(
  WidgetTester tester,
  ServicesReadyRepository repo,
) async {
  await tester.binding.setSurfaceSize(const Size(1200, 800));
  await tester.pumpWidget(
    MaterialApp(
      theme: AdminTheme.light,
      home: Scaffold(
        body: SingleChildScrollView(
          child: ServicesStatusCard(
            repository: repo,
            interval: const Duration(hours: 1),
          ),
        ),
      ),
    ),
  );
  await tester.pump(); // let getReady() complete
}

Future<void> _unmount(WidgetTester tester) async {
  await tester.pumpWidget(const SizedBox()); // cancels the poll timer
  await tester.binding.setSurfaceSize(null);
}

void main() {
  for (final field in <String, Object>{
    'network_name': 123,
    'cursor': false,
    'incomplete_reason': [],
    'cursor_daa_score': '123',
    'node_virtual_daa_score': {},
    'history_from_genesis': 'true',
  }.entries) {
    testWidgets('malformed HTTP coverage ${field.key} is unavailable', (
      tester,
    ) async {
      await _pumpCard(
        tester,
        HttpServicesReadyRepository(
          baseUrl: 'http://127.0.0.1:8090/api/v1/services',
          client: MockClient(
            (_) async => http.Response(
              jsonEncode({
                'status': 'not_ready',
                'coverage': {field.key: field.value},
              }),
              503,
            ),
          ),
        ),
      );
      expect(tester.takeException(), isNull);
      expect(find.text('unreachable'), findsOneWidget);
      expect(find.text('controller unreachable'), findsNothing);
      expect(find.text('not_ready'), findsNothing);
      await _unmount(tester);
    });
  }

  testWidgets('ready shows the ready badge and a check chip', (tester) async {
    await _pumpCard(
      tester,
      _FakeRepo(
        () async => ServicesReady.fromJson({
          'status': 'ready',
          'checks': {'database': 'ok'},
          'coverage': {'network_name': 'qaspa-pq-devnet-1'},
        }),
      ),
    );
    expect(find.text('ready'), findsOneWidget);
    expect(find.text('database: ok'), findsOneWidget);
    expect(find.text('qaspa-pq-devnet-1'), findsOneWidget);
    await _unmount(tester);
  });

  testWidgets('not_ready shows the status badge and the summary', (
    tester,
  ) async {
    await _pumpCard(
      tester,
      _FakeRepo(
        () async => ServicesReady.fromJson({
          'status': 'not_ready',
          'checks': {'database': 'ok', 'freshness': 'stale'},
          'coverage': <String, dynamic>{},
        }),
      ),
    );
    expect(find.text('not_ready'), findsOneWidget);
    expect(find.text('freshness: stale'), findsOneWidget);
    expect(
      find.text('Index and node are not at a consistent checkpoint.'),
      findsOneWidget,
    );
    await _unmount(tester);
  });

  testWidgets('a stopped node shows the Node unavailable badge and text', (
    tester,
  ) async {
    await _pumpCard(
      tester,
      _FakeRepo(
        () async => ServicesReady.fromJson({
          'status': 'not_ready',
          'checks': {
            'database': 'ok',
            'schema': 'ok',
            'index_progress': 'incomplete_history',
            'chain': 'ok',
            'node_chain': 'unverified',
            'freshness': 'unknown',
            'capabilities': 'incomplete',
          },
          'coverage': {
            'history_from_genesis': true,
            'cursor': 'c0ffee',
            'cursor_daa_score': 4321,
            'network_name': 'kaspa-devnet',
            'incomplete_reason': 'source_unavailable',
          },
        }),
      ),
    );
    final badge = tester.widget<StatusBadge>(
      find.widgetWithText(StatusBadge, 'Node unavailable'),
    );
    expect(badge.status, StatusType.warning);
    expect(find.text('not_ready'), findsNothing);
    expect(
      find.text(
        'Node unavailable — indexing is paused. Showing data indexed up to DAA 4321; '
        'it resumes automatically when the node returns.',
      ),
      findsOneWidget,
    );
    expect(find.text('Index acceptance history is incomplete.'), findsNothing);
    await _unmount(tester);
  });

  testWidgets('a failing request shows unreachable and the operator hint', (
    tester,
  ) async {
    await _pumpCard(
      tester,
      _FakeRepo(() async => throw Exception('connection refused')),
    );
    expect(find.text('unreachable'), findsOneWidget);
    expect(find.textContaining('tunnel not open'), findsOneWidget);
    expect(find.textContaining('connection refused'), findsOneWidget);
    await _unmount(tester);
  });
}
