import unittest
from decimal import Decimal
from arithfold.domain import minor, posted, movement, balance


class Bank(unittest.TestCase):
    def test_amounts(self):
        self.assertEqual(minor('1.234,00', 'EUR', ','), 123400)
        self.assertEqual(minor('12,345', 'JPY'), 12345)
        for bad in ('1.005', 'NaN', '1e5', '1,00', '9999999999999999999999', 1.0):
            with self.assertRaises(ValueError):
                minor(bad, 'USD')
        self.assertEqual(posted(Decimal('1.005'), 'USD'), (100, Decimal('-0.005')))
        self.assertEqual(posted(Decimal('1.015'), 'USD'), (102, Decimal('0.005')))
        self.assertEqual(movement('', '100', '', 'USD', '.', 1), 10000)
        self.assertEqual(movement('', '', '100', 'USD', '.', 1), -10000)
        self.assertEqual(balance(50000, [10000, -4000], 56000), 0)
        self.assertIsNone(balance(None, [], 0))
