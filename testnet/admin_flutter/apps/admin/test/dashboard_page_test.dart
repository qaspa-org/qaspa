import 'dart:async';
import 'dart:convert';

import 'package:admin_data/admin_data.dart';
import 'package:admin_design_system/admin_design_system.dart';
import 'package:admin_domain/admin_domain.dart';
import 'package:dashboard_domain/dashboard_domain.dart';
import 'package:dashboard_presentation/dashboard_presentation.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:get_it/get_it.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

/// The testnet controller as the dashboard store sees it: [getStats] and [watchStats] are the two calls of init.
class _FakeCluster implements ClusterRepository {
  final Future<ClusterStats> Function() stats;
  final Stream<ClusterStats> Function() watch;

  _FakeCluster({required this.stats, required this.watch});

  @override
  Future<ClusterStats> getStats() => stats();

  @override
  Stream<ClusterStats> watchStats() => watch();

  @override
  Future<Cluster> getCluster() => throw UnimplementedError();

  @override
  Future<NetworkInfo> getNetworkInfo() => throw UnimplementedError();

  @override
  Future<void> startCluster() => throw UnimplementedError();

  @override
  Future<void> stopCluster() => throw UnimplementedError();
}

const _direct = 'http://127.0.0.1:8080';
const _proxy = 'http://127.0.0.1:8090/api/v1/services';

/// The real client against a stubbed Services `/ready` that answers 200 `ready`.
HttpServicesReadyRepository _readyServices(List<Uri> requests) =>
    HttpServicesReadyRepository(
      baseUrl: _direct,
      client: MockClient((request) async {
        requests.add(request.url);
        return http.Response(
          json.encode({
            'status': 'ready',
            'checks': {'database': 'ok', 'chain': 'ok'},
            'coverage': {'network_name': 'qaspa-pq-devnet-1'},
          }),
          200,
        );
      }),
    );

Future<void> _pumpPage(
  WidgetTester tester, {
  required ClusterRepository cluster,
  required ServicesReadyRepository services,
}) async {
  final getIt = GetIt.instance;
  getIt.registerSingleton<ServicesReadyRepository>(services);
  getIt.registerSingleton<DashboardStore>(
    DashboardStore(
      GetClusterStatsUseCase(cluster),
      WatchClusterStatsUseCase(cluster),
    ),
  );
  await tester.binding.setSurfaceSize(const Size(1200, 1000));
  await tester.pumpWidget(
    MaterialApp(
      theme: AdminTheme.light,
      home: const Scaffold(body: DashboardPage()),
    ),
  );
  // Let the card's first GET /ready and the dashboard init settle; never pumpAndSettle (spinners animate forever).
  await tester.pump();
  await tester.pump(const Duration(milliseconds: 50));
}

/// Unmounts the page, which cancels the card's poll timer and any spinner ticker; the test fails on a pending timer.
Future<void> _unmount(WidgetTester tester) async {
  await tester.pumpWidget(const SizedBox());
  await tester.binding.setSurfaceSize(null);
}

void main() {
  tearDown(() async {
    DashboardModule.resetForTesting();
    await GetIt.instance.reset();
  });

  testWidgets(
    'controller init that never completes: the Services card (direct) is ready, only the cluster waits',
    (tester) async {
      final requests = <Uri>[];
      final never = Completer<ClusterStats>();
      await _pumpPage(
        tester,
        cluster: _FakeCluster(
          stats: () => never.future,
          watch: () => const Stream.empty(),
        ),
        services: _readyServices(requests),
      );

      expect(requests, [Uri.parse('$_direct/ready')]);
      expect(find.text('ready'), findsOneWidget);
      expect(find.text('database: ok'), findsOneWidget);
      expect(find.text('Read directly from the Services API'), findsOneWidget);
      expect(
        find.text('Connecting to the testnet controller...'),
        findsOneWidget,
      );
      expect(find.byType(ErrorView), findsNothing);
      expect(find.text('Initializing dashboard...'), findsNothing);
      expect(never.isCompleted, isFalse);

      // The card keeps polling on its own while init is still pending.
      await tester.pump(const Duration(seconds: 10));
      await tester.pump();
      expect(requests, hasLength(2));
      expect(find.text('ready'), findsOneWidget);

      await _unmount(tester);
    },
  );

  testWidgets(
    'controller init that fails: the Services card (direct) is ready, the error stays in the cluster section',
    (tester) async {
      final requests = <Uri>[];
      await _pumpPage(
        tester,
        cluster: _FakeCluster(
          stats: () async =>
              throw const NetworkException('connection refused', statusCode: 0),
          watch: () => throw StateError('controller events unavailable'),
        ),
        services: _readyServices(requests),
      );

      expect(find.text('ready'), findsOneWidget);
      expect(find.text('qaspa-pq-devnet-1'), findsOneWidget);
      final error = tester.widget<ErrorView>(find.byType(ErrorView));
      expect(error.title, 'Testnet controller unavailable');
      expect(error.message, contains('controller events unavailable'));
      expect(error.onRetry, isNotNull);
      // The error replaced only the cluster section: the card is still above it.
      expect(
        tester.getTopLeft(find.text('Services API')).dy,
        lessThan(tester.getTopLeft(find.byType(ErrorView)).dy),
      );

      await _unmount(tester);
    },
  );

  testWidgets(
    'proxy unreachable: the card says the controller is down, not that the Services API is',
    (tester) async {
      final requests = <Uri>[];
      await _pumpPage(
        tester,
        cluster: _FakeCluster(
          stats: () async =>
              throw const NetworkException('connection refused', statusCode: 0),
          watch: () => throw StateError('controller events unavailable'),
        ),
        services: HttpServicesReadyRepository(
          baseUrl: _proxy,
          client: MockClient((request) async {
            requests.add(request.url);
            throw http.ClientException('XMLHttpRequest error.', request.url);
          }),
        ),
      );

      expect(requests, [Uri.parse('$_proxy/ready')]);
      expect(find.text('controller unreachable'), findsOneWidget);
      expect(find.text('ready'), findsNothing);
      expect(
        find.text(
          'Read through the testnet controller (Services /ready proxy)',
        ),
        findsOneWidget,
      );
      expect(
        find.textContaining('Testnet controller unreachable'),
        findsOneWidget,
      );
      expect(find.textContaining('SERVICES_API_URL'), findsOneWidget);

      await _unmount(tester);
    },
  );

  testWidgets(
    'proxy answers 502: the controller is up but the Services API is not',
    (tester) async {
      await _pumpPage(
        tester,
        cluster: _FakeCluster(
          stats: () => Completer<ClusterStats>().future,
          watch: () => const Stream.empty(),
        ),
        services: HttpServicesReadyRepository(
          baseUrl: _proxy,
          client: MockClient(
            (_) async => http.Response(
              json.encode({
                'error': 'http://127.0.0.1:8080/ready: error sending request',
              }),
              502,
            ),
          ),
        ),
      );

      expect(find.text('unreachable'), findsOneWidget);
      expect(find.text('controller unreachable'), findsNothing);
      expect(
        find.textContaining('The testnet controller answered'),
        findsOneWidget,
      );
      expect(find.textContaining('error sending request'), findsOneWidget);

      await _unmount(tester);
    },
  );

  testWidgets(
    'cluster stats follow the controller stream (e.g. pilot stop: 0 running, 0 synced)',
    (tester) async {
      ClusterStats stats(int running, int synced, double hashrate) =>
          ClusterStats(
            totalNodes: 3,
            runningNodes: running,
            syncedNodes: synced,
            totalMiners: 3,
            runningMiners: running == 0 ? 0 : 2,
            totalBlockCount: 100,
            virtualDaaScore: 100,
            totalPeers: running * 2,
            totalMempoolSize: 0,
            totalHashrate: hashrate,
            timestamp: DateTime(2026),
          );
      final updates = StreamController<ClusterStats>.broadcast();
      await _pumpPage(
        tester,
        cluster: _FakeCluster(
          stats: () async => stats(3, 3, 18.5),
          watch: () => updates.stream,
        ),
        services: _readyServices([]),
      );
      expect(find.text('3 running'), findsOneWidget);
      expect(find.text('18.50 H/s'), findsOneWidget);

      updates.add(stats(0, 0, 0));
      await tester.pump();
      expect(find.text('0 running'), findsOneWidget);
      expect(find.text('3 running'), findsNothing);
      expect(find.text('0.00 H/s'), findsOneWidget);
      expect(find.text('0 active'), findsOneWidget);

      updates.add(stats(3, 3, 19.0));
      await tester.pump();
      expect(find.text('3 running'), findsOneWidget);
      expect(find.text('19.00 H/s'), findsOneWidget);

      await _unmount(tester);
      await updates.close();
    },
  );

  testWidgets(
    'controller lost after a sample: the old values are not shown as current; the next sample is live again',
    (tester) async {
      ClusterStats stats(int running, double hashrate) => ClusterStats(
        totalNodes: 3,
        runningNodes: running,
        syncedNodes: running,
        totalMiners: 2,
        runningMiners: 2,
        totalBlockCount: 100,
        virtualDaaScore: 100,
        totalPeers: 4,
        totalMempoolSize: 0,
        totalHashrate: hashrate,
        timestamp: DateTime(2026, 12, 11, 10, 20, 30),
      );
      final updates = StreamController<ClusterStats>.broadcast();
      final requests = <Uri>[];
      final failedRefresh = Completer<ClusterStats>();
      final freshRefresh = Completer<ClusterStats>();
      var calls = 0;
      await _pumpPage(
        tester,
        cluster: _FakeCluster(
          stats: () => switch (++calls) {
            1 => Future.value(stats(3, 18.5)),
            2 => failedRefresh.future,
            _ => freshRefresh.future,
          },
          watch: () => updates.stream,
        ),
        services: _readyServices(requests),
      );
      expect(find.text('3 running'), findsOneWidget);
      expect(find.text('18.50 H/s'), findsOneWidget);
      expect(find.byKey(const Key('cluster-stats-stale')), findsNothing);

      // What ClusterRepositoryImpl.watchStats emits when the controller socket is lost.
      updates.addError(
        const NetworkException(
          'Lost the connection to the testnet controller',
          statusCode: 0,
        ),
      );
      await tester.pump();
      expect(find.text('3 running'), findsNothing);
      expect(find.text('18.50 H/s'), findsNothing);
      expect(find.text('3'), findsNothing);
      expect(find.text(ClusterStatsGrid.unknownValue), findsNWidgets(8));
      expect(find.byKey(const Key('cluster-stats-stale')), findsOneWidget);
      expect(find.textContaining('Last sample at 10:20:30'), findsOneWidget);
      // No fabricated zeros either.
      expect(find.text('0 running'), findsNothing);
      expect(find.text('0.00 H/s'), findsNothing);
      // The Services card reads the Services API directly and stays ready.
      expect(find.text('ready'), findsOneWidget);

      final store = GetIt.instance<DashboardStore>();
      final failed = store.refresh();
      await tester.pump();
      expect(store.isLoading, isTrue);
      expect(find.text(ClusterStatsGrid.unknownValue), findsNWidgets(8));
      expect(find.text('18.50 H/s'), findsNothing);
      failedRefresh.completeError(StateError('refresh failed'));
      await failed;
      await tester.pump();
      expect(find.text(ClusterStatsGrid.unknownValue), findsNWidgets(8));

      final fresh = store.refresh();
      await tester.pump();
      expect(find.text(ClusterStatsGrid.unknownValue), findsNWidgets(8));
      freshRefresh.complete(stats(1, 5.0));
      await fresh;
      await tester.pump();
      expect(find.byKey(const Key('cluster-stats-stale')), findsNothing);
      expect(find.text('1 running'), findsOneWidget);
      expect(find.text('5.00 H/s'), findsOneWidget);

      updates.add(stats(2, 9.0));
      await tester.pump();
      expect(find.byKey(const Key('cluster-stats-stale')), findsNothing);
      expect(find.text(ClusterStatsGrid.unknownValue), findsNothing);
      expect(find.text('2 running'), findsOneWidget);
      expect(find.text('9.00 H/s'), findsOneWidget);

      await _unmount(tester);
      await updates.close();
    },
  );

  testWidgets(
    'page left while the controller GET is pending: no subscription or state after it resolves; re-entry works',
    (tester) async {
      final pending = Completer<ClusterStats>();
      var listens = 0;
      final updates = StreamController<ClusterStats>.broadcast(
        onListen: () => listens++,
      );
      final sample = ClusterStats(
        totalNodes: 3,
        runningNodes: 3,
        syncedNodes: 3,
        totalMiners: 2,
        runningMiners: 2,
        totalBlockCount: 100,
        virtualDaaScore: 100,
        totalPeers: 4,
        totalMempoolSize: 0,
        totalHashrate: 18.5,
        timestamp: DateTime(2026),
      );
      var calls = 0;
      await _pumpPage(
        tester,
        cluster: _FakeCluster(
          stats: () => ++calls == 1 ? pending.future : Future.value(sample),
          watch: () => updates.stream,
        ),
        services: _readyServices([]),
      );
      expect(
        find.text('Connecting to the testnet controller...'),
        findsOneWidget,
      );

      // Leave the page, then let the controller answer.
      await tester.pumpWidget(const SizedBox());
      pending.complete(sample);
      await tester.pump();
      await tester.pump();

      final store = GetIt.instance<DashboardStore>();
      expect(listens, 0);
      expect(updates.hasListener, isFalse);
      expect(store.stats, isNull);
      expect(DashboardModule.isInitialized, isFalse);

      // Coming back initializes afresh and subscribes once.
      await tester.pumpWidget(
        MaterialApp(
          theme: AdminTheme.light,
          home: const Scaffold(body: DashboardPage()),
        ),
      );
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 50));
      expect(DashboardModule.isInitialized, isTrue);
      expect(listens, 1);
      expect(find.text('3 running'), findsOneWidget);

      await _unmount(tester);
      expect(updates.hasListener, isFalse);
      await updates.close();
    },
  );
}
