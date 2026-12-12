import 'dart:convert';

import 'package:admin_domain/admin_domain.dart';
import 'package:http/http.dart' as http;

/// Reads `GET /ready` from the Qaspa services API. GET only.
class HttpServicesReadyRepository implements ServicesReadyRepository {
  final http.Client _client;

  @override
  final String baseUrl;

  HttpServicesReadyRepository({http.Client? client, required this.baseUrl})
    : _client = client ?? http.Client();

  @override
  Future<ServicesReady> getReady() async {
    final response = await _client
        .get(Uri.parse('$baseUrl/ready'))
        .timeout(const Duration(seconds: 10));
    // 503 carries the same JSON body with status "not_ready".
    if (response.statusCode != 200 && response.statusCode != 503) {
      throw NetworkException(
        'GET /ready failed${_proxyError(response.body)}',
        statusCode: response.statusCode,
      );
    }
    try {
      final ready = ServicesReady.fromJson(
        json.decode(response.body) as Map<String, dynamic>,
      );
      final expectedStatus = response.statusCode == 200 ? 'ready' : 'not_ready';
      if (ready.status != expectedStatus) {
        throw NetworkException(
          'GET /ready: status does not match HTTP response',
          statusCode: response.statusCode,
        );
      }
      return ready;
    } on FormatException {
      throw const NetworkException('GET /ready: invalid JSON', statusCode: 0);
    } on TypeError {
      throw const NetworkException(
        'GET /ready: unexpected JSON',
        statusCode: 0,
      );
    }
  }

  /// The controller's /api/v1/services/ready proxy answers 502 with `{"error": "..."}`.
  static String _proxyError(String body) {
    try {
      final error = (json.decode(body) as Map<String, dynamic>)['error'];
      return error is String ? ': $error' : '';
    } on Object {
      return '';
    }
  }
}
