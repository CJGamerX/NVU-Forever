"""Tests for tools/release/check_workflows.py (#1999): the repository's own workflows pass,
and each rule catches what it is for."""

import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tools" / "release"))

import check_workflows as cw  # noqa: E402

SHA = "d1527c8f67ef9af357290475d4af4b0fab8f12e0"

GOOD = f"""name: release
permissions:
  contents: read
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: Swatinem/rust-cache@{SHA} # v2
        with:
          workspaces: x
  publish:
    needs: build
    permissions:
      contents: write
    steps:
      - name: Release
        uses: softprops/action-gh-release@{SHA} # v3
"""


class CheckWorkflows(unittest.TestCase):
    def test_the_repositorys_workflows_pass(self):
        files = sorted((ROOT / ".github" / "workflows").glob("*.yml"))
        self.assertTrue(files)
        for f in files:
            self.assertEqual(cw.problems_in(f.name, f.read_text(encoding="utf-8")), [], f.name)
        self.assertEqual(cw.main(ROOT), 0)

    def test_the_workflows_build_with_the_pinned_toolchain(self):
        pinned = cw.pinned_toolchain(ROOT)
        self.assertIsNotNone(pinned)
        self.assertNotEqual(pinned, "stable")
        seen = 0
        for f in sorted((ROOT / ".github" / "workflows").glob("*.yml")):
            text = f.read_text(encoding="utf-8")
            seen += sum(1 for line in text.splitlines() if cw.TOOLCHAIN.match(line))
            self.assertEqual(cw.toolchain_problems(f.name, text, pinned), [], f.name)
        self.assertGreater(seen, 0)

    def test_a_floating_or_other_toolchain_is_refused(self):
        step = "      - uses: dtolnay/rust-toolchain@{} # stable\n        with:\n          toolchain: {}\n"
        self.assertEqual(cw.toolchain_problems("ci.yml", step.format(SHA, '"1.2.3"'), "1.2.3"), [])
        self.assertEqual(cw.toolchain_problems("ci.yml", step.format(SHA, "1.2.3 # pinned"), "1.2.3"), [])
        p = cw.toolchain_problems("ci.yml", step.format(SHA, "stable"), "1.2.3")
        self.assertEqual(p, ["ci.yml:3: toolchain 'stable', not '1.2.3' as rust-toolchain.toml names"])
        p = cw.toolchain_problems("ci.yml", step.format(SHA, "'1.2.4'"), "1.2.3")
        self.assertEqual(len(p), 1, p)
        p = cw.toolchain_problems("ci.yml", step.format(SHA, "stable"), None)
        self.assertTrue(p and "names no channel" in p[0], p)

    def test_the_pinned_toolchain_is_read_from_the_file(self):
        import tempfile

        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            self.assertIsNone(cw.pinned_toolchain(root))
            (root / "rust-toolchain.toml").write_text('# c\n[toolchain]\nchannel = "1.2.3"\n', encoding="utf-8")
            self.assertEqual(cw.pinned_toolchain(root), "1.2.3")

    def test_a_good_release_workflow_passes(self):
        self.assertEqual(cw.problems_in("release.yml", GOOD), [])

    def test_write_at_the_top_is_refused(self):
        text = GOOD.replace("permissions:\n  contents: read\njobs:", "permissions:\n  contents: write\njobs:")
        p = cw.problems_in("release.yml", text)
        self.assertTrue(any("the workflow's permissions write contents" in x for x in p), p)
        self.assertTrue(any("do not give contents: read" in x for x in p), p)
        p = cw.problems_in("release.yml", GOOD.replace("permissions:\n  contents: read\n", "permissions: write-all\n", 1))
        self.assertTrue(any("write *" in x for x in p), p)

    def test_no_workflow_permissions_is_refused(self):
        p = cw.problems_in("release.yml", GOOD.replace("permissions:\n  contents: read\n", "", 1))
        self.assertEqual(p, ["release.yml: no workflow-level permissions (the token would get the repository's default)"])

    def test_write_in_another_job_or_workflow_is_refused(self):
        # The build job, or the publish job of a workflow not listed.
        text = GOOD.replace("    runs-on: ubuntu-latest\n    steps:", "    runs-on: ubuntu-latest\n    permissions:\n      contents: write\n    steps:", 1)
        self.assertEqual(cw.problems_in("release.yml", text), ["release.yml: job build writes contents, and is not listed in WRITERS"])
        self.assertEqual(cw.problems_in("ci.yml", GOOD), ["ci.yml: job publish writes contents, and is not listed in WRITERS"])

    def test_another_write_only_where_the_job_and_permission_are_listed(self):
        # main-red.yml's alarm may write issues (#7891); no other job, file or permission.
        text = GOOD.replace("      contents: write\n", "      issues: write\n").replace("  publish:", "  alarm:")
        self.assertEqual(cw.problems_in("main-red.yml", text), [])
        self.assertEqual(cw.problems_in("ci.yml", text), ["ci.yml: job alarm writes issues, and is not listed in WRITERS"])
        other = text.replace("issues: write", "pull-requests: write")
        self.assertEqual(cw.problems_in("main-red.yml", other), ["main-red.yml: job alarm writes pull-requests, and is not listed in WRITERS"])

    def test_third_party_actions_need_a_sha_and_a_comment(self):
        p = cw.problems_in("release.yml", GOOD.replace(f"Swatinem/rust-cache@{SHA} # v2", "Swatinem/rust-cache@v2"))
        self.assertEqual(len(p), 1)
        self.assertIn("Swatinem/rust-cache is pinned to 'v2', not a commit SHA", p[0])
        p = cw.problems_in("release.yml", GOOD.replace(f"rust-cache@{SHA} # v2", "rust-cache@main"))
        self.assertIn("pinned to 'main'", p[0])
        p = cw.problems_in("release.yml", GOOD.replace(f"action-gh-release@{SHA} # v3", f"action-gh-release@{SHA}"))
        self.assertEqual(len(p), 1)
        self.assertIn("has no '# <tag>' comment", p[0])
        # GitHub's own actions and local ones may stay on a tag or path.
        local = GOOD.replace("actions/checkout@v7", "./.github/actions/local")
        self.assertEqual(cw.problems_in("release.yml", local), [])


if __name__ == "__main__":
    unittest.main()
