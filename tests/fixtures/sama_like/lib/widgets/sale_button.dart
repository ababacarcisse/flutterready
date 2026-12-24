import 'package:flutter/material.dart';

class SaleButton extends StatelessWidget {
  const SaleButton({super.key, required this.onPressed});

  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) => FilledButton(onPressed: onPressed, child: const Text('Sell'));
}
