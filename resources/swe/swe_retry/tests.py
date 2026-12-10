import unittest

from retry import retry_call


class RetryTests(unittest.TestCase):
    def test_success_on_first_attempt(self):
        calls = []
        self.assertEqual(retry_call(lambda: calls.append(1) or 42, 1), 42)
        self.assertEqual(len(calls), 1)

    def test_retries_until_success(self):
        calls = []

        def operation():
            calls.append(1)
            if len(calls) < 3:
                raise ValueError("not yet")
            return "done"

        self.assertEqual(retry_call(operation, 3), "done")
        self.assertEqual(len(calls), 3)

    def test_raises_last_error_after_exhaustion(self):
        calls = []

        def operation():
            calls.append(1)
            raise ValueError("boom")

        with self.assertRaisesRegex(ValueError, "boom"):
            retry_call(operation, 2)
        self.assertEqual(len(calls), 2)

    def test_zero_attempts_does_not_call_operation(self):
        calls = []
        with self.assertRaises(RuntimeError):
            retry_call(lambda: calls.append(1), 0)
        self.assertEqual(calls, [])

    def test_negative_attempts_do_not_call_operation(self):
        calls = []
        with self.assertRaises(RuntimeError):
            retry_call(lambda: calls.append(1), -2)
        self.assertEqual(calls, [])
