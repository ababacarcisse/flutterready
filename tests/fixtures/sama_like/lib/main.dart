import 'package:flutter/material.dart';
import 'package:widgets_like/widgets_like.dart';

import 'screens/home.dart';

void main() => runApp(const SamaApp());

class SamaApp extends StatelessWidget {
  const SamaApp({super.key});

  @override
  Widget build(BuildContext context) => const MaterialApp(home: HomeScreen());
}
