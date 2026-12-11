import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:get_it/get_it.dart';

import '../stores/dashboard_store.dart';

class DashboardModule {
  static Completer<void>? _initCompleter;
  static bool _initialized = false;

  static Future<void> init() async {
    // Thread-safe initialization using Completer
    if (_initialized) return;

    final completer = _initCompleter;
    if (completer != null) {
      // Another init is in progress, wait for it
      return completer.future;
    }

    _initCompleter = Completer<void>()
      // Only a concurrent init() listens to this future; without one, a failure must not surface as an uncaught
      // error (the caller of this init() gets it through rethrow).
      ..future.ignore();

    try {
      final store = GetIt.instance<DashboardStore>();
      await store.init();
      _initialized = true;
      _initCompleter?.complete();
    } catch (e) {
      _initCompleter?.completeError(e);
      rethrow;
    } finally {
      _initCompleter = null;
    }
  }

  static void dispose() {
    if (!_initialized) return;

    final store = GetIt.instance<DashboardStore>();
    store.dispose();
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
