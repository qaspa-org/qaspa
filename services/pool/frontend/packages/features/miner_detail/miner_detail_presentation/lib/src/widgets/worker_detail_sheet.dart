import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:design_system/design_system.dart';
import 'package:pool_domain/pool_domain.dart';
import 'package:timeago/timeago.dart' as timeago;

class WorkerDetailSheet extends StatelessWidget {
  final MinerWorker worker;

  const WorkerDetailSheet({super.key, required this.worker});

  @override
  Widget build(BuildContext context) {
    return Container(
      decoration: BoxDecoration(
        color: Theme.of(context).colorScheme.surface,
        borderRadius: const BorderRadius.vertical(top: Radius.circular(20)),
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          const SizedBox(height: 8),
          Container(
            width: 40,
            height: 4,
            decoration: BoxDecoration(
              color: Theme.of(context).colorScheme.onSurfaceVariant.withAlpha(100),
              borderRadius: BorderRadius.circular(2),
            ),
          ),
          Padding(
            padding: const EdgeInsets.all(24),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                WorkerDetailHeader(worker: worker),
                const SizedBox(height: 24),
                WorkerDetailStats(worker: worker),
                const SizedBox(height: 24),
                WorkerDetailActions(worker: worker),
                const SizedBox(height: 16),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class WorkerDetailHeader extends StatelessWidget {
  final MinerWorker worker;

  const WorkerDetailHeader({super.key, required this.worker});

  @override
  Widget build(BuildContext context) {
    return Row(
      children: [
        CircleAvatar(
          radius: 28,
          backgroundColor: worker.isOnline
              ? PoolColors.success.withAlpha(30)
              : PoolColors.offline.withAlpha(30),
          child: Icon(
            Icons.computer,
            size: 32,
            color: worker.isOnline ? PoolColors.success : PoolColors.offline,
          ),
        ),
        const SizedBox(width: 16),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                worker.name,
                style: Theme.of(context).textTheme.titleLarge?.copyWith(
                      fontWeight: FontWeight.bold,
                    ),
              ),
              const SizedBox(height: 4),
              StatusIndicator(
                status: worker.isOnline ? StatusType.online : StatusType.offline,
                label: worker.isOnline ? 'Online' : 'Offline',
                showPulse: worker.isOnline,
              ),
            ],
          ),
        ),
      ],
    );
  }
}

class WorkerDetailStats extends StatelessWidget {
  final MinerWorker worker;

  const WorkerDetailStats({super.key, required this.worker});

  @override
  Widget build(BuildContext context) {
    return Column(
      children: [
        WorkerStatRow(
          icon: Icons.speed,
          label: 'Current Hashrate',
          value: Hashrate(worker.hashrate).format(),
        ),
        const SizedBox(height: 12),
        WorkerStatRow(
          icon: Icons.check_circle,
          iconColor: PoolColors.success,
          label: 'Accepted Shares',
          value: worker.sharesAccepted.toString(),
        ),
        const SizedBox(height: 12),
        WorkerStatRow(
          icon: Icons.cancel,
          iconColor: PoolColors.error,
          label: 'Rejected Shares',
          value: worker.sharesRejected.toString(),
        ),
        if (worker.lastShareAt != null) ...[
          const SizedBox(height: 12),
          WorkerStatRow(
            icon: Icons.access_time,
            label: 'Last Share',
            value: _formatTimeAgo(worker.lastShareAt!),
          ),
        ],
        const SizedBox(height: 12),
        WorkerStatRow(
          icon: Icons.pie_chart,
          label: 'Rejection Rate',
          value: _calculateRejectionRate(),
          valueColor: _getRejectionRateColor(),
        ),
      ],
    );
  }

  String _formatTimeAgo(String isoDate) {
    try {
      final date = DateTime.parse(isoDate);
      return timeago.format(date);
    } catch (e) {
      return isoDate;
    }
  }

  String _calculateRejectionRate() {
    final total = worker.sharesAccepted + worker.sharesRejected;
    if (total == 0) return '0%';
    final rate = (worker.sharesRejected / total) * 100;
    return '${rate.toStringAsFixed(2)}%';
  }

  Color _getRejectionRateColor() {
    final total = worker.sharesAccepted + worker.sharesRejected;
    if (total == 0) return PoolColors.success;
    final rate = (worker.sharesRejected / total) * 100;
    if (rate < 1) return PoolColors.success;
    if (rate < 5) return PoolColors.warning;
    return PoolColors.error;
  }
}

class WorkerStatRow extends StatelessWidget {
  final IconData icon;
  final Color? iconColor;
  final String label;
  final String value;
  final Color? valueColor;

  const WorkerStatRow({
    super.key,
    required this.icon,
    this.iconColor,
    required this.label,
    required this.value,
    this.valueColor,
  });

  @override
  Widget build(BuildContext context) {
    return Row(
      children: [
        Icon(
          icon,
          size: 20,
          color: iconColor ?? Theme.of(context).colorScheme.primary,
        ),
        const SizedBox(width: 12),
        Expanded(
          child: Text(
            label,
            style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                  color: Theme.of(context).colorScheme.onSurfaceVariant,
                ),
          ),
        ),
        Text(
          value,
          style: Theme.of(context).textTheme.bodyLarge?.copyWith(
                fontWeight: FontWeight.w600,
                color: valueColor,
              ),
        ),
      ],
    );
  }
}

class WorkerDetailActions extends StatelessWidget {
  final MinerWorker worker;

  const WorkerDetailActions({super.key, required this.worker});

  @override
  Widget build(BuildContext context) {
    return Row(
      children: [
        Expanded(
          child: OutlinedButton.icon(
            onPressed: () => _copyWorkerName(context),
            icon: const Icon(Icons.copy, size: 18),
            label: const Text('Copy Name'),
          ),
        ),
      ],
    );
  }

  void _copyWorkerName(BuildContext context) {
    HapticFeedback.lightImpact();
    Clipboard.setData(ClipboardData(text: worker.name));
    // Keep the messenger before the bottom sheet closes
    final messenger = ScaffoldMessenger.of(context);
    Navigator.of(context).pop();
    messenger.showSnackBar(
      const SnackBar(
        content: Text('Worker name copied'),
        duration: Duration(seconds: 2),
      ),
    );
  }
}
