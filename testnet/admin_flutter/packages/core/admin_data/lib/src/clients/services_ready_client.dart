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
        'GET /ready failed',
        statusCode: response.statusCode,
      );
    }
    try {
      return ServicesReady.fromJson(
        json.decode(response.body) as Map<String, dynamic>,
      );
    } on FormatException {
      throw const NetworkException('GET /ready: invalid JSON', statusCode: 0);
    } on TypeError {
      throw const NetworkException(
        'GET /ready: unexpected JSON',
        statusCode: 0,
      );
    }
  }
}
