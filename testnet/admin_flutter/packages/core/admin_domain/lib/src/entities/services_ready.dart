/// Readiness of the Qaspa services API: `GET /ready` (services/api/cmd/api/ready.go).
/// The API answers 200 when ready and 503 with the same JSON body when not.
class ServicesReady {
  /// `ready` or `not_ready`.
  final String status;

  /// Check name -> state, e.g. `database: ok`, `freshness: stale`. Keys vary by API version.
  final Map<String, String> checks;

  /// Index coverage: cursor, cursor_daa_score, node_virtual_daa_score, network_name, history_*, views, ...
  final Map<String, dynamic> coverage;

  const ServicesReady({
    required this.status,
    required this.checks,
    required this.coverage,
  });

  factory ServicesReady.fromJson(Map<String, dynamic> json) => ServicesReady(
    status: json['status'] as String? ?? 'unknown',
    checks: {
      for (final e in (json['checks'] as Map? ?? const {}).entries)
        '${e.key}': '${e.value}',
    },
    coverage: Map<String, dynamic>.from(json['coverage'] as Map? ?? const {}),
  );

  bool get isReady => status == 'ready';
  String? get networkName => coverage['network_name'] as String?;
  String? get cursor => coverage['cursor'] as String?;
  int? get cursorDaaScore => (coverage['cursor_daa_score'] as num?)?.toInt();
  int? get nodeVirtualDaaScore =>
      (coverage['node_virtual_daa_score'] as num?)?.toInt();
  bool? get historyFromGenesis => coverage['history_from_genesis'] as bool?;
  String? get incompleteReason => coverage['incomplete_reason'] as String?;

  /// How far the index cursor is behind the node's virtual DAA score (negative: node behind index).
  int? get daaLag {
    final cursor = cursorDaaScore;
    final node = nodeVirtualDaaScore;
    return cursor == null || node == null ? null : node - cursor;
  }

  /// Same reading as the Explorer (services/explorer/app/utils/indexState.ts).
  String get summary {
    if (isReady) return 'Index ready for the expected chain.';
    final c = checks;
    if (c['database'] == 'unavailable') return 'Indexer database unavailable.';
    if (c['chain'] == 'wrong_chain') {
      return 'Index belongs to a different chain.';
    }
    if (c['chain'] == 'unverified' ||
        c['index_progress'] == 'incomplete_history') {
      // Explorer: "The index does not have complete acceptance history." The reason (e.g. a pruned start or
      // missing_accepting_block while catching up) is shown separately as the incomplete reason.
      return 'Index acceptance history is incomplete.';
    }
    if ((c['chain'] != null && c['chain'] != 'ok') ||
        (c['node_chain'] != null && c['node_chain'] != 'ok')) {
      return 'Chain could not be verified.';
    }
    if (c['freshness'] == 'stale' || c['freshness'] == 'node_behind_index') {
      return 'Index and node are not at a consistent checkpoint.';
    }
    return 'Index not ready yet.';
  }
}

/// Read-only source of [ServicesReady].
abstract interface class ServicesReadyRepository {
  /// Base URL of the services API, e.g. http://127.0.0.1:8080.
  String get baseUrl;

  Future<ServicesReady> getReady();
}
