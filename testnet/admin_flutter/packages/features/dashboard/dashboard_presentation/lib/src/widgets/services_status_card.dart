import 'dart:async';

import 'package:admin_design_system/admin_design_system.dart';
import 'package:admin_domain/admin_domain.dart';
import 'package:flutter/material.dart';

/// Services API readiness (`GET /ready`): status, each check, network and index cursor vs node DAA.
/// Read-only: polls every [interval]. It does not wait for the cluster (controller) data. Through the controller's
/// proxy (the default) it depends on the controller answering and says so when it does not; a directly configured
/// Services endpoint keeps working while the controller is down.
class ServicesStatusCard extends StatefulWidget {
  final ServicesReadyRepository repository;
  final Duration interval;

  const ServicesStatusCard({
    super.key,
    required this.repository,
    this.interval = const Duration(seconds: 10),
  });

  @override
  State<ServicesStatusCard> createState() => _ServicesStatusCardState();
}

class _ServicesStatusCardState extends State<ServicesStatusCard> {
  Timer? _timer;
  ServicesReady? _ready;
  String? _error;

  /// The last failed request got no HTTP answer at all (connection refused, timeout, blocked by the browser).
  bool _noAnswer = false;
  bool _loading = false;

  @override
  void initState() {
    super.initState();
    _refresh();
    _timer = Timer.periodic(widget.interval, (_) => _refresh());
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  Future<void> _refresh() async {
    if (_loading) return;
    setState(() => _loading = true);
    try {
      final ready = await widget.repository.getReady();
      if (mounted) {
        setState(() {
          _ready = ready;
          _error = null;
          _noAnswer = false;
        });
      }
    } catch (e) {
      if (mounted) {
        setState(() {
          _ready = null;
          _error = e.toString();
          // The client turns every HTTP answer it cannot use into a NetworkException; anything else never got one.
          _noAnswer = e is! NetworkException;
        });
      }
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final secondary = theme.brightness == Brightness.dark
        ? AdminColors.textSecondaryDark
        : AdminColors.textSecondaryLight;
    final ready = _ready;
    final viaProxy = isControllerServicesProxy(widget.repository.baseUrl);
    final controllerDown = viaProxy && _error != null && _noAnswer;
    final badge = switch ((ready, _error)) {
      (_, String _) when controllerDown => const StatusBadge(
        label: 'controller unreachable',
        status: StatusType.error,
      ),
      (_, String _) => const StatusBadge(
        label: 'unreachable',
        status: StatusType.error,
      ),
      (final ServicesReady r, _) when r.isReady => const StatusBadge(
        label: 'ready',
        status: StatusType.success,
      ),
      (final ServicesReady r, _) when r.isNodeUnavailable => const StatusBadge(
        label: 'Node unavailable',
        status: StatusType.warning,
      ),
      (final ServicesReady r, _) => StatusBadge(
        label: r.status,
        status: StatusType.warning,
      ),
      _ => const StatusBadge(label: 'checking', status: StatusType.info),
    };

    return Card(
      child: Padding(
        padding: const EdgeInsets.all(AdminSpacing.lg),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                const Icon(Icons.dns_outlined, color: AdminColors.info),
                const SizedBox(width: AdminSpacing.sm),
                Text('Services API', style: theme.textTheme.titleMedium),
                const SizedBox(width: AdminSpacing.sm),
                badge,
                Expanded(
                  child: Text(
                    '${widget.repository.baseUrl}/ready',
                    overflow: TextOverflow.ellipsis,
                    textAlign: TextAlign.end,
                    style: theme.textTheme.bodySmall?.copyWith(
                      color: secondary,
                    ),
                  ),
                ),
                IconButton(
                  tooltip: 'Refresh',
                  onPressed: _loading ? null : _refresh,
                  icon: const Icon(Icons.refresh, size: 18),
                ),
              ],
            ),
            Text(
              viaProxy
                  ? 'Read through the testnet controller (Services /ready proxy)'
                  : 'Read directly from the Services API',
              style: theme.textTheme.bodySmall?.copyWith(color: secondary),
            ),
            const SizedBox(height: AdminSpacing.sm),
            if (_error != null) ...[
              Text(switch ((viaProxy, _noAnswer)) {
                (true, true) =>
                  'Testnet controller unreachable: this card reads the Services /ready through the controller, so '
                      'Services readiness is unknown while the controller is down. To read the Services API '
                      'directly, build with SERVICES_API_URL.',
                (true, false) =>
                  'The testnet controller answered, but not with a usable Services /ready: Services API not '
                      'running, tunnel not open, or SERVICES_READY_URL wrong.',
                (false, _) =>
                  'Services API not reachable: not running, tunnel not open, or this origin not in its '
                      'CORS_ALLOWED_ORIGINS.',
              }, style: theme.textTheme.bodyMedium),
              const SizedBox(height: AdminSpacing.xs),
              Text(
                _error!,
                style: theme.textTheme.bodySmall?.copyWith(
                  color: AdminColors.error,
                ),
              ),
            ] else if (ready != null) ...[
              Text(ready.summary, style: theme.textTheme.bodyMedium),
              const SizedBox(height: AdminSpacing.md),
              Wrap(
                spacing: AdminSpacing.sm,
                runSpacing: AdminSpacing.sm,
                children: [
                  for (final check in ready.checks.entries)
                    StatusBadge(
                      label: '${check.key}: ${check.value}',
                      status: check.value == 'ok'
                          ? StatusType.success
                          : StatusType.warning,
                      showDot: false,
                    ),
                ],
              ),
              const SizedBox(height: AdminSpacing.md),
              _row('Network', ready.networkName ?? '-', secondary),
              _row(
                'Index cursor DAA',
                '${ready.cursorDaaScore ?? '-'}',
                secondary,
              ),
              _row(
                'Node virtual DAA',
                '${ready.nodeVirtualDaaScore ?? '-'}',
                secondary,
              ),
              _row('Index lag (DAA)', '${ready.daaLag ?? '-'}', secondary),
              _row('History from genesis', switch (ready.historyFromGenesis) {
                true => 'yes',
                false => 'no',
                null => '-',
              }, secondary),
              if (ready.incompleteReason != null)
                _row('Incomplete reason', ready.incompleteReason!, secondary),
            ],
          ],
        ),
      ),
    );
  }

  Widget _row(String label, String value, Color labelColor) => Padding(
    padding: const EdgeInsets.only(bottom: AdminSpacing.xs),
    child: Row(
      children: [
        SizedBox(
          width: 180,
          child: Text(label, style: TextStyle(color: labelColor)),
        ),
        Expanded(child: SelectableText(value)),
      ],
    ),
  );
}
