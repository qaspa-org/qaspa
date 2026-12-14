import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:admin_data/admin_data.dart';
import 'package:admin_domain/admin_domain.dart';
import 'package:test/test.dart';

/// A stand-in for the controller's `/ws/events`: a real WebSocket server on a fixed loopback port that sends one
/// ClusterUpdated sample to each client that connects, and can be stopped and started again on the same port.
class _Controller {
  final int port;
  HttpServer? _server;
  final _sockets = <WebSocket>[];
  int runningNodes = 3;
  double hashrate = 18.5;

  _Controller(this.port);

  Future<void> start() async {
    final server = await HttpServer.bind(InternetAddress.loopbackIPv4, port);
    _server = server;
    server.listen((request) async {
      final socket = await WebSocketTransformer.upgrade(request);
      _sockets.add(socket);
      socket.add(json.encode(_sample()));
      socket.listen((_) {}, onDone: () => _sockets.remove(socket));
    });
  }

  /// Stops only the controller: every open socket is closed and the port refuses new connections.
  Future<void> stop() async {
    for (final socket in List.of(_sockets)) {
      await socket.close();
    }
    _sockets.clear();
    await _server?.close(force: true);
    _server = null;
  }

  Map<String, dynamic> _sample() => {
    'type': 'ClusterUpdated',
    'data': {
      'nodes': {
        for (var i = 0; i < 3; i++)
          'node-$i': {
            'status': i < runningNodes ? 'running' : 'stopped',
            'metrics': {
              'block_count': 100,
              'virtual_daa_score': 100,
              'is_synced': i < runningNodes,
            },
          },
      },
      'miners': {
        'miner-0': {'status': 'running', 'hashrate': hashrate},
      },
    },
  };
}

Future<void> _until(bool Function() condition, String what) async {
  final deadline = DateTime.now().add(const Duration(seconds: 15));
  while (!condition()) {
    if (DateTime.now().isAfter(deadline)) {
      fail('timed out waiting for $what');
    }
    await Future<void>.delayed(const Duration(milliseconds: 20));
  }
}

void main() {
  test(
    'controller socket lost: watchStats reports it; after a restart the next sample is data again',
    () async {
      // Reserve a free port, then run the controller on it for the whole test.
      final probe = await ServerSocket.bind(InternetAddress.loopbackIPv4, 0);
      final port = probe.port;
      await probe.close();
      final controller = _Controller(port);
      await controller.start();

      final wsClient = EventsWebSocketClient(
        wsUrl: 'ws://127.0.0.1:$port/ws/events',
      );
      final repo = ClusterRepositoryImpl(
        apiClient: AdminApiClient(baseUrl: 'http://127.0.0.1:$port'),
        wsClient: wsClient,
      );

      final seen = <String>[];
      final sub = repo.watchStats().listen(
        (stats) => seen.add(
          'stats ${stats.runningNodes} running ${stats.totalHashrate}',
        ),
        onError: (Object e) => seen.add('lost: $e'),
        onDone: () => seen.add('done'),
      );
      // Another consumer of the shared events stream (nodes, miners): it must see neither an error nor a close.
      final otherEvents = <String>[];
      final otherSub = wsClient.events.listen(
        (msg) => otherEvents.add(msg['type'] as String),
        onError: (Object e) => otherEvents.add('error'),
        onDone: () => otherEvents.add('done'),
      );

      await _until(() => seen.isNotEmpty, 'the first sample');
      expect(seen, ['stats 3 running 18.5']);
      expect(wsClient.isConnected, isTrue);

      await controller.stop();
      await _until(() => seen.length > 1, 'the lost connection');
      expect(seen[1], startsWith('lost: '));
      expect(
        seen[1],
        contains('Lost the connection to the testnet controller'),
      );
      expect(wsClient.isConnected, isFalse);

      // The controller comes back with different values; no reload, the shared client reconnects on its own.
      controller
        ..runningNodes = 2
        ..hashrate = 9.0;
      await controller.start();
      await _until(
        () => seen.last == 'stats 2 running 9.0',
        'a fresh sample after the restart',
      );
      expect(wsClient.isConnected, isTrue);
      expect(seen.where((e) => e == 'done'), isEmpty);
      expect(otherEvents, everyElement('ClusterUpdated'));
      expect(otherEvents.length, greaterThanOrEqualTo(2));

      await sub.cancel();
      await otherSub.cancel();
      wsClient.dispose();
      await controller.stop();
    },
    timeout: const Timeout(Duration(seconds: 60)),
  );

  test(
    'a late listener is told at once that the controller is down',
    () async {
      final probe = await ServerSocket.bind(InternetAddress.loopbackIPv4, 0);
      final port = probe.port;
      await probe.close();

      final wsClient = EventsWebSocketClient(
        wsUrl: 'ws://127.0.0.1:$port/ws/events',
      );
      final repo = ClusterRepositoryImpl(
        apiClient: AdminApiClient(baseUrl: 'http://127.0.0.1:$port'),
        wsClient: wsClient,
      );
      // Nothing listens on the port: the first attempt fails.
      final first = repo.watchStats().listen((_) {}, onError: (Object _) {});
      await _until(() => wsClient.isConnected == false, 'the failed attempt');

      final errors = <Object>[];
      final lateSub = repo.watchStats().listen((_) {}, onError: errors.add);
      await Future<void>.delayed(Duration.zero);
      expect(errors, hasLength(1));
      expect(errors.single, isA<NetworkException>());

      await first.cancel();
      await lateSub.cancel();
      wsClient.dispose();
    },
    timeout: const Timeout(Duration(seconds: 30)),
  );
}
