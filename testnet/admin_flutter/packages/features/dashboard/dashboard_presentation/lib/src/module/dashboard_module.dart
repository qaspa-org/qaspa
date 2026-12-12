import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:get_it/get_it.dart';

import '../stores/dashboard_store.dart';

class DashboardModule {
  static Completer<void>? _initCompleter;
  static bool _initialized = false;

  /// Bumped by [dispose]: an [init] that resolves after it leaves the module uninitialized.
  static int _generation = 0;

  static Future<void> init() async {
    // Thread-safe initialization using Completer
    if (_initialized) return;

    final completer = _initCompleter;
    if (completer != null) {
      // Another init is in progress, wait for it
      return completer.future;
    }

    final generation = _generation;
    final own = _initCompleter = Completer<void>()
      // Only a concurrent init() listens to this future; without one, a failure must not surface as an uncaught
      // error (the caller of this init() gets it through rethrow).
      ..future.ignore();

    try {
      final store = GetIt.instance<DashboardStore>();
      await store.init();
      // Disposed while the controller GET was pending: the store has already dropped that init (no subscription);
      // a later init starts afresh.
      if (generation == _generation) _initialized = true;
      own.complete();
    } catch (e) {
      own.completeError(e);
      rethrow;
    } finally {
      if (identical(_initCompleter, own)) _initCompleter = null;
    }
  }

  /// Unsubscribes the store, including from an [init] still pending (which then subscribes nothing when it resolves).
  static void dispose() {
    final getIt = GetIt.instance;
    final pending = _initCompleter != null;
    if (!_initialized && !pending) return;

    _generation++;
    if (getIt.isRegistered<DashboardStore>()) getIt<DashboardStore>().dispose();
    _initialized = false;
    _initCompleter = null;
  }

  /// Whether [init] has completed and the store is subscribed.
  static bool get isInitialized => _initialized;

  /// Forgets any initialization, including one still pending. Tests only: a page test whose init never completes
  /// would otherwise make every later [init] in the same isolate wait for it.
  @visibleForTesting
  static void resetForTesting() {
    _initialized = false;
    _initCompleter = null;
  }

  static DashboardStore get store => GetIt.instance<DashboardStore>();
}
