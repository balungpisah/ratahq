#!/usr/bin/env python3
"""Regressions for the Rust test index and the gate name reader."""

import tempfile
import unittest
from pathlib import Path

from _rust_tests import RustTest, index
from check_gate_references import names_in_shell


class IndexTests(unittest.TestCase):
    def test_names_follow_module_declarations(self):
        with tempfile.TemporaryDirectory() as directory:
            crate = Path(directory) / "demo"
            for name, text in {
                "Cargo.toml": '[package]\nname = "demo"\n',
                "src/lib.rs": '#[cfg(test)]\nmod tests {\n    #[test]\n    fn inline() {}\n}\n'
                '#[path = "other_tests.rs"]\nmod renamed;\nmod outer;\n',
                "src/other_tests.rs": "#[tokio::test]\nasync fn by_path() {}\nfn helper() {}\n",
                "src/outer.rs": "mod inner;\n",
                "src/outer/inner.rs": "#[test]\n#[ignore]\nfn nested() {}\n",
                "src/unreached.rs": "#[test]\nfn not_compiled() {}\n",
                "tests/journey.rs": "#[test]\nfn end_to_end() {}\n",
            }.items():
                path = crate / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(text)
            self.assertEqual(
                {(test.kind, test.target, test.name, test.ignored) for test in index(crate.parent)},
                {
                    ("lib", "demo", "tests::inline", False),
                    ("lib", "demo", "renamed::by_path", False),
                    ("lib", "demo", "outer::inner::nested", True),
                    ("test", "journey", "end_to_end", False),
                },
            )


class ShellNameTests(unittest.TestCase):
    TESTS = [
        RustTest("demo", "lib", "demo", "tests::present", False),
        RustTest("demo", "test", "journey", "end_to_end", False),
    ]

    def missing(self, text: str) -> list[str]:
        named = names_in_shell(text, self.TESTS)
        self.assertTrue(named, "no name was read")
        return [name for name, exists in named if not exists]

    def test_present_names_pass_and_absent_names_do_not(self):
        for template in (
            "for required_test in \\\n    present \\\n    {}; do\n",
            "tests=(\n    present\n    {}\n)\n",
            'required_tests="$required_tests\npresent\n{}"\n',
            'grep -Eq "test {}( ok)" "$log"\n',
            "cargo test --locked -p demo --lib {} -- --nocapture\n",
        ):
            self.assertEqual(self.missing(template.format("present")), [])
            self.assertEqual(self.missing(template.format("absent")), ["absent"])

    def test_library_filter_uses_the_selected_package(self):
        for option in ("-p other", "--package=other", "--package other"):
            self.assertEqual(self.missing(f"cargo test {option} --lib present"), ["present"])
        tests = self.TESTS + [RustTest("other", "lib", "other", "tests::present", False)]
        self.assertEqual(names_in_shell("cargo test -p demo --lib present", tests), [("present", True)])
        self.assertEqual(self.missing("cargo test --lib -p other present"), ["present"])

    def test_list_entries_identify_one_runnable_test(self):
        tests = self.TESTS + [
            RustTest("demo", "lib", "demo", "other::present", False),
            RustTest("demo", "lib", "demo", "tests::skipped", True),
        ]
        self.assertEqual(
            names_in_shell("tests=(present skipped other::present)", tests),
            [("present", False), ("skipped", False), ("other::present", True)],
        )
        tests.append(RustTest("other", "lib", "other", "other::present", False))
        self.assertEqual(names_in_shell("tests=(other::present)", tests), [("other::present", False)])
        self.assertEqual(names_in_shell("run-named-test.sh demo lib other::present", tests),
                         [("demo lib other::present", True)])

    def test_a_named_test_needs_its_exact_package_target_and_path(self):
        run = '"$DIR/run-named-test.sh" '
        self.assertEqual(self.missing(run + "demo lib \\\n    tests::present"), [])
        self.assertEqual(self.missing(run + "demo test journey end_to_end"), [])
        for wrong in ("demo lib present", "other lib tests::present", "demo test other end_to_end"):
            self.assertEqual(len(self.missing(run + wrong)), 1, wrong)


if __name__ == "__main__":
    unittest.main()
