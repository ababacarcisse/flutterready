import 'package:flutter/material.dart';

class PriceTag extends StatelessWidget {
  const PriceTag({super.key, required this.amount});

  final num amount;

  @override
  Widget build(BuildContext context) => Chip(label: Text('$amount'));
}
