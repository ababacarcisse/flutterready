// Re-exports the in-SDK Material library on purpose (MUI-LEGACY-EXPORT):
// `dart fix` does not rewrite re-exports, so the scan must find this one.
export 'package:flutter/material.dart';

import 'package:flutter/material.dart';

/// A small widget so this file is more than a re-export.
class TestbedBadge extends StatelessWidget {
  const TestbedBadge({super.key, required this.label});

  final String label;

  @override
  Widget build(BuildContext context) => Chip(label: Text(label));
}
