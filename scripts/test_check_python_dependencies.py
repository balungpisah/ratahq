"""Regression checks for the gate runtime's PEP 440 requirement matching."""

import unittest

from packaging.specifiers import InvalidSpecifier

from check_python_dependencies import local_module_names, specifier_matches


class SpecifierTests(unittest.TestCase):
    def test_pep440_boundaries(self):
        for version, spec, expected in [
            ("5.0.0rc1", ">=4.26,<5", False),
            ("4.26.0rc1", ">=4.26,<5", False),
            ("4.26.1", "==4.26", False),
            ("4.26.0", "==4.26", True),
            ("4.26.1", "==4.26.*", True),
            ("4.26.1", ">=4.26,<5", True),
            ("5.0", ">=4.26,<5", False),
            ("4.26.post1", ">4.26", False),
            ("4.26+local", "==4.26", True),
        ]:
            with self.subTest(version=version, spec=spec):
                self.assertEqual(specifier_matches(version, spec), expected)

    def test_malformed_specifier_is_not_silently_accepted(self):
        with self.assertRaises(InvalidSpecifier):
            specifier_matches("4.26", "not-a-specifier")

    def test_the_python_sdk_is_a_local_module(self):
        self.assertIn("ratahq_consumer", local_module_names())


if __name__ == "__main__":
    unittest.main()
