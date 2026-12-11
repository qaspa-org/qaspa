import 'package:admin_design_system/admin_design_system.dart';
import 'package:admin_domain/admin_domain.dart';
import 'package:flutter/material.dart';
import 'package:flutter_mobx/flutter_mobx.dart';
import 'package:get_it/get_it.dart';

import '../module/dashboard_module.dart';
import '../stores/dashboard_store.dart';
import '../widgets/cluster_stats_grid.dart';
import 'package:dashboard_presentation/src/widgets/services_status_card.dart';

/// The Services card is built at once and polls on its own; only the cluster section waits for
/// [DashboardModule.init] (the testnet controller), so a slow or failing controller never hides or delays the card.
class DashboardPage extends StatefulWidget {
  const DashboardPage({super.key});

  @override
  State<DashboardPage> createState() => _DashboardPageState();
}

class _DashboardPageState extends State<DashboardPage> {
  late Future<void> _initFuture;

  @override
  void initState() {
    super.initState();
    _initFuture = DashboardModule.init();
  }

  @override
  void dispose() {
    DashboardModule.dispose();
    super.dispose();
  }

  void _retryInit() {
    if (mounted) {
      setState(() {
        _initFuture = DashboardModule.init();
      });
    }
  }

  Future<void> _refresh() async {
    if (DashboardModule.isInitialized) {
      await DashboardModule.store.refresh();
    } else {
      _retryInit();
    }
  }

  @override
  Widget build(BuildContext context) {
    return RefreshIndicator(
      onRefresh: _refresh,
      child: SingleChildScrollView(
        physics: const AlwaysScrollableScrollPhysics(),
        padding: const EdgeInsets.all(AdminSpacing.lg),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            ServicesStatusCard(
              repository: GetIt.instance<ServicesReadyRepository>(),
            ),
            const SizedBox(height: AdminSpacing.lg),
            Text(
              'Cluster Overview',
              style: Theme.of(context).textTheme.headlineMedium,
            ),
            const SizedBox(height: AdminSpacing.lg),
            FutureBuilder<void>(
              future: _initFuture,
              builder: (context, snapshot) {
                if (snapshot.connectionState != ConnectionState.done) {
                  return const LoadingIndicator(
                    message: 'Connecting to the testnet controller...',
                  );
                }
                if (snapshot.hasError) {
                  return ErrorView(
                    title: 'Testnet controller unavailable',
                    message: snapshot.error.toString(),
                    onRetry: _retryInit,
                  );
                }
                return const _ClusterSection();
              },
            ),
          ],
        ),
      ),
    );
  }
}

class _ClusterSection extends StatelessWidget {
  const _ClusterSection();

  @override
  Widget build(BuildContext context) {
    final store = GetIt.instance<DashboardStore>();
    return Observer(
      builder: (_) {
        if (store.isLoading && !store.hasStats) {
          return const LoadingIndicator(message: 'Loading cluster stats...');
        }
        if (store.error != null && !store.hasStats) {
          return ErrorView(
            title: 'Testnet controller unavailable',
            message: store.error,
            onRetry: store.refresh,
          );
        }
        return ClusterStatsGrid(store: store);
      },
    );
  }
}
