import 'package:get_it/get_it.dart';
import 'package:admin_data/admin_data.dart';
import 'package:admin_domain/admin_domain.dart';
import 'package:dashboard_domain/dashboard_domain.dart';
import 'package:dashboard_presentation/dashboard_presentation.dart';
import 'package:nodes_domain/nodes_domain.dart';
import 'package:nodes_presentation/nodes_presentation.dart';
import 'package:miners_domain/miners_domain.dart';
import 'package:miners_presentation/miners_presentation.dart';
import 'package:logs_domain/logs_domain.dart';
import 'package:logs_presentation/logs_presentation.dart';
import 'package:dag_domain/dag_domain.dart';
import 'package:dag_data/dag_data.dart';
import 'package:dag_presentation/dag_presentation.dart';

final getIt = GetIt.instance;

Future<void> configureDependencies() async {
  // Core - Data layer
  configureAdminDataDependencies(getIt);

  // Services API readiness (GET /ready). Default: the controller's read-only proxy of the Services API's
  // /ready (SERVICES_READY_URL, the release bundle's http://127.0.0.1:8080/ready), so the page needs no extra
  // CORS origin on the Services API. Set SERVICES_API_URL=http://127.0.0.1:8080 to read the API directly.
  getIt.registerLazySingleton<ServicesReadyRepository>(
    () => HttpServicesReadyRepository(
      baseUrl: const String.fromEnvironment(
        'SERVICES_API_URL',
        defaultValue: 'http://127.0.0.1:8090/api/v1/services',
      ),
    ),
  );

  // Dashboard feature
  configureDashboardDomainDependencies(getIt);
  configureDashboardPresentationDependencies(getIt);

  // Nodes feature
  configureNodesDomainDependencies(getIt);
  configureNodesPresentationDependencies(getIt);

  // Miners feature
  configureMinersDomainDependencies(getIt);
  configureMinersPresentationDependencies(getIt);

  // Logs feature
  configureLogsDomainDependencies(getIt);
  configureLogsPresentationDependencies(getIt);

  // DAG feature (data must come before domain for interfaces)
  configureDagDataDependencies(getIt);
  configureDagDomainDependencies(getIt);
  configureDagPresentationDependencies(getIt);
}
