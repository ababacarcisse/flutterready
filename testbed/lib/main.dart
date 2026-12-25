// The app imports the in-SDK Material and Cupertino libraries on purpose
// (MUI-LEGACY-IMPORT), and lib/src/ui.dart re-exports Material
// (MUI-LEGACY-EXPORT). Do not migrate them: the test expects both findings.
import 'package:flutter/cupertino.dart';
import 'package:flutter/material.dart';

import 'src/ui.dart' as ui;

void main() => runApp(const TestbedApp());

class TestbedApp extends StatelessWidget {
  const TestbedApp({super.key});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'ready_testbed',
      theme: ThemeData(colorSchemeSeed: Colors.indigo),
      home: const HomePage(),
    );
  }
}

class HomePage extends StatelessWidget {
  const HomePage({super.key});

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('ready_testbed')),
      body: const Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text('This app exists to be scanned by FlutterReady.'),
            SizedBox(height: 16),
            CupertinoActivityIndicator(),
            SizedBox(height: 16),
            ui.TestbedBadge(label: 'testbed'),
          ],
        ),
      ),
    );
  }
}
