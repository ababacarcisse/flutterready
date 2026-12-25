import 'package:flutter_test/flutter_test.dart';
import 'package:ready_testbed/main.dart';

void main() {
  testWidgets('shows the home page', (tester) async {
    await tester.pumpWidget(const TestbedApp());
    expect(find.text('ready_testbed'), findsOneWidget);
  });
}
