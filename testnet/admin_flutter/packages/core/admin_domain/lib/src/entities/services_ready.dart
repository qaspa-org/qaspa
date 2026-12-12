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

  factory ServicesReady.fromJson(Map<String, dynamic> json) {
    final coverage = Map<String, dynamic>.from(
      json['coverage'] as Map? ?? const {},
    );
    // Reject malformed known fields at the parsing boundary, not in widgets.
    // Omitted and null optional fields remain valid; unknown keys are preserved.
    for (final key in ['network_name', 'cursor', 'incomplete_reason']) {
      if (coverage[key] != null && coverage[key] is! String) {
        throw FormatException('Invalid coverage field: $key');
      }
    }
    for (final key in ['cursor_daa_score', 'node_virtual_daa_score']) {
      if (coverage[key] != null && coverage[key] is! num) {
        throw FormatException('Invalid coverage field: $key');
      }
    }
    if (coverage['history_from_genesis'] != null &&
        coverage['history_from_genesis'] is! bool) {
      throw const FormatException('Invalid coverage field: history_from_genesis');
    }
    return ServicesReady(
      status: json['status'] as String? ?? 'unknown',
      checks: {
        for (final e in (json['checks'] as Map? ?? const {}).entries)
          '${e.key}': '${e.value}',
      },
      coverage: coverage,
    );
  }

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

  /// The node is down and nothing else is wrong (Explorer `node_unavailable`): the indexer lost its only source
  /// (every acceptance gap is `source_unavailable`), or the API cannot reach the node (`node_chain` unverified,
  /// `freshness` unknown) while the index itself is complete. Indexing is paused at the cursor. A wrong or unverified
  /// chain, any other coverage gap, malformed or inconsistent claims, an outdated schema or an index that has not
  /// started keep their own reading, and so does an unavailable database: true exactly when [summary] gives the
  /// node-unavailable text.
  bool get isNodeUnavailable {
    final c = checks;
    if (isReady || c['database'] == 'unavailable') return false;
    final schema = c['schema'];
    final coverageCheck = c['coverage'];
    if (c['chain'] != 'ok' ||
        (schema != null && schema.isNotEmpty && schema != 'ok') ||
        (coverageCheck != null && coverageCheck.isNotEmpty)) {
      return false;
    }
    final caps = c['capabilities'];
    if (caps != null &&
        caps.isNotEmpty &&
        caps != 'ok' &&
        caps != 'incomplete') {
      return false;
    }
    final gaps = (incompleteReason ?? '')
        .split(',')
        .where((g) => g.isNotEmpty)
        .toList();
    if (gaps.isNotEmpty) {
      return c['index_progress'] == 'incomplete_history' &&
          gaps.every((g) => g == 'source_unavailable');
    }
    return c['index_progress'] == 'ok' &&
        c['node_chain'] == 'unverified' &&
        c['freshness'] == 'unknown';
  }

  /// Same reading as the Explorer (services/explorer/app/utils/indexState.ts).
  String get summary {
    if (isReady) return 'Index ready for the expected chain.';
    final c = checks;
    if (c['database'] == 'unavailable') return 'Indexer database unavailable.';
    if (c['chain'] == 'wrong_chain') {
      return 'Index belongs to a different chain.';
    }
    if (isNodeUnavailable) {
      final daa = cursorDaaScore;
      return daa != null
          ? 'Node unavailable — indexing is paused. Showing data indexed up to DAA $daa; '
                'it resumes automatically when the node returns.'
          : 'Node unavailable — indexing is paused. Showing data indexed so far; '
                'it resumes automatically when the node returns.';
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

/// Path of the testnet controller's read-only proxy of the Services API's `/ready` (`GET /api/v1/services/ready`).
const servicesReadyProxyPath = '/api/v1/services';

/// Whether [baseUrl] is the controller's proxy rather than the Services API itself: then `/ready` can only be read
/// while the testnet controller answers.
bool isControllerServicesProxy(String baseUrl) {
  final path = Uri.tryParse(baseUrl)?.path ?? '';
  return path.replaceFirst(RegExp(r'/+$'), '') == servicesReadyProxyPath;
}

/// Read-only source of [ServicesReady].
abstract interface class ServicesReadyRepository {
  /// Base URL of the services API, e.g. http://127.0.0.1:8080.
  String get baseUrl;

  Future<ServicesReady> getReady();
}
