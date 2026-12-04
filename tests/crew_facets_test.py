#!/usr/bin/env python3
"""Exercise facet routing and the compartment wall through the kit CLI."""
import shutil
import io
from contextlib import redirect_stdout, redirect_stderr
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

REPO = Path(__file__).resolve().parent.parent
SCRIPT = REPO / "scripts/crew_decisions.py"
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "scripts"))
import crew_decisions as crew  # noqa: E402


class Facets(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.home = Path(temp.name)
        self.member = self.home / "member"
        shutil.copytree(REPO / "crew/_template", self.member)
        replacements = {"NAME": "Ada", "SLUG": "ada", "PRONOUNS": "she/her",
                        "PRINCIPAL": "Sam", "PRINCIPAL_SLUG": "sam", "PRINCIPAL_PRONOUNS": "they/them"}
        for path in self.member.rglob("*"):
            if path.is_file():
                text = path.read_text()
                for key, value in replacements.items():
                    text = text.replace("{{" + key + "}}", value)
                path.write_text(text)
        self.template_member = json.loads((self.member / "member.json").read_text())
        self.template_decisions = (self.member / "decisions.md").read_text()
        self.skills = self.home / "skills"
        self.skills.mkdir()
        self.env = {**os.environ, "HOME": str(self.home), "CLAUDE_PROJECT_DIR": "",
                    "PYTHONDONTWRITEBYTECODE": "1"}
        member = json.loads((self.member / "member.json").read_text())
        member["compartments"] = "compartments.json"
        member["codebook"]["categories"] = ["scope", "methods", "verification"]
        self.write("member.json", member)
        self.write("compartments.json", {
            "version": 1, "fenced": ["~/fenced-folder"],
            "core": {"files": ["decisions.md"]},
            "compartments": {name: {"folders": [f"~/projects/{name}"]}
                             for name in ("alpha", "beta")}})
        for name in ("projects/alpha", "projects/beta", "fenced-folder"):
            (self.home / name).mkdir(parents=True)
        self.config = {
            "version": 1, "skills_dir": str(self.skills),
            "facets": {
                "planner": {"label": "Planner", "categories": ["scope", "methods"],
                              "skills": ["plan-work"]},
                "maker": {"label": "Maker", "categories": ["verification"], "skills": ["verify-work"]}},
            "exempt_skills": {"shared-work": "shared by every facet"}}
        self.save()
        self.head = "# Decisions\n\n## Calibration\nHEAD-MARKER\n\n"
        self.sections = ["### verification\nVERIFY-MARKER\n\n",
                         "### scope\nSCOPE-MARKER\n\n", "### methods\nMETHODS-MARKER\n"]
        (self.member / "decisions.md").write_text(
            self.head + "## By kind of question\n\n" + "".join(self.sections) + "## Later\nLATER-MARKER\n")
        for facet in self.config["facets"]:
            self.text(f"facets/{facet}.md", f"CORE-{facet}\n")
            for compartment in ("alpha", "beta", "unsorted"):
                self.text(f"compartments/{compartment}/facets/{facet}.md", f"{compartment}-{facet}\n")

    def text(self, name, value):
        path = self.member / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(value)
        return path

    def write(self, name, value):
        self.text(name, json.dumps(value))

    def save(self):
        self.write("facets.json", self.config)

    def run_cli(self, *args, fixture=True, cwd=None):
        if fixture:
            args = ("--member", str(self.member / "member.json"), *args)
        return subprocess.run([sys.executable, str(SCRIPT), *args], cwd=cwd or self.home,
                              env=self.env, capture_output=True, text=True, timeout=60)

    def success(self, *args):
        result = self.run_cli(*args)
        self.assertEqual(result.returncode, 0, result.stderr)
        return result.stdout

    def refused(self, code, *args):
        result = self.run_cli(*args)
        self.assertEqual(result.returncode, code, result.stderr)
        self.assertEqual(result.stdout, "")
        self.assertTrue(result.stderr.startswith("crew_decisions: "), result.stderr)
        return result

    def test_fixtures_use_system_temp_folder(self):
        self.assertEqual(self.home.parent, Path(tempfile.gettempdir()))

    def test_list_and_for(self):
        self.assertEqual(self.success("facet", "list"),
                         "planner\tPlanner\tscope, methods\nmaker\tMaker\tverification\n")
        self.assertEqual(self.success("facet", "for", "methods"), "planner\n")
        self.refused(1, "facet", "for", "absent")

    def test_load_one_and_union(self):
        text = self.success("facet", "load", "planner")
        self.assertTrue(text.startswith(self.head + "## By kind of question\n"))
        for marker in ("SCOPE-MARKER", "METHODS-MARKER", "CORE-planner"):
            self.assertIn(marker, text)
        for marker in ("VERIFY-MARKER", "LATER-MARKER", "CORE-maker", "alpha-", "beta-", "unsorted-"):
            self.assertNotIn(marker, text)
        text = self.success("facet", "load", "planner", "maker", "planner")
        self.assertLess(text.index("VERIFY-MARKER"), text.index("SCOPE-MARKER"))
        self.assertLess(text.index("SCOPE-MARKER"), text.index("METHODS-MARKER"))
        self.assertTrue(text.endswith("\nCORE-planner\n\nCORE-maker\n"))
        self.assertEqual(text.count("SCOPE-MARKER"), 1)
        self.assertEqual(text.count("CORE-planner"), 1)

    def test_compartment_wall_and_override(self):
        for cwd, override, expected in (("alpha", (), "alpha"), ("beta", (), "beta"),
                                       ("alpha", ("--compartment", "beta"), "beta")):
            with self.subTest(cwd=cwd, override=override):
                text = self.success("facet", "load", "planner", "--cwd", f"~/projects/{cwd}", *override)
                self.assertIn(f"{expected}-planner", text)
                for other in {"alpha", "beta", "unsorted"} - {expected}:
                    self.assertNotIn(f"{other}-planner", text)
        with patch.dict(os.environ, self.env):
            shim = crew
            member = shim.load_member(shim.read_member(self.member / "member.json"))
            resolved = shim.resolve_compartment(member, "auto", str(self.home))
            self.assertNotIn(resolved, ("alpha", "beta", "unsorted", "fenced"))
        text = self.success("facet", "load", "planner", "--cwd", str(self.home))
        for name in ("alpha", "beta", "unsorted"):
            self.assertNotIn(f"{name}-planner", text)

    def test_fenced_even_with_override(self):
        for extra in ((), ("--compartment", "alpha")):
            result = self.refused(4, "facet", "load", "planner", "--cwd", "~/fenced-folder", *extra)
            self.assertEqual(result.stderr, "crew_decisions: refusing: this folder is fenced\n")

    def test_function_api_facet_fences(self):
        with patch.dict(os.environ, self.env):
            member = crew.load_member(crew.read_member(self.member / "member.json"))
            with self.assertRaisesRegex(crew.Fenced, "^refusing: this folder is fenced$"):
                crew.facet_fences(member, "~/fenced-folder", ("~/fenced-folder",))
            with self.assertRaisesRegex(crew.Fenced, "^refusing: fenced$"):
                crew.facet_fences(member, str(self.home), (None, "~/fenced-folder"))
            self.assertIsNone(crew.facet_fences(member, str(self.home), (None,)))
            self.assertIsNone(crew.facet_fences(member, str(self.home), (self.member,)))

    def test_fence_precedes_all_facet_reads_and_validation(self):
        fence = self.home / "fenced-folder"
        for value in (None, "{broken"):
            if value is None:
                (self.member / "facets.json").unlink()
            else:
                self.text("facets.json", value)
            for command in (("list",), ("for", "absent"), ("load", "absent"), ("check",)):
                with self.subTest(value=value, command=command):
                    result = self.run_cli("facet", *command, cwd=fence)
                    self.assertEqual((result.returncode, result.stdout, result.stderr),
                                     (4, "", "crew_decisions: refusing: this folder is fenced\n"))
        result = self.refused(4, "facet", "check", "--skills-dir", str(fence))
        self.assertEqual(result.stderr, "crew_decisions: refusing: fenced\n")

    def test_configured_skills_directory_is_fence_checked(self):
        fence = self.home / "fenced-folder"
        private_names = ("PRIVATE-SKILL-ONE", "PRIVATE-SKILL-TWO")
        for name in private_names:
            (fence / name).mkdir()
        self.config["skills_dir"] = "~/fenced-folder"
        self.save()
        result = self.refused(4, "facet", "check")
        self.assertEqual(result.stderr, "crew_decisions: refusing: fenced\n")
        for name in private_names:
            self.assertNotIn(name, result.stderr)

    def test_skills_listing_skips_fenced_children(self):
        (self.home / "fenced-folder/private-skill").mkdir()
        (self.home / "loose").mkdir()
        self.config["skills_dir"] = "~"
        self.config["exempt_skills"].update({"member": "fixture", "projects": "fixture", "skills": "fixture"})
        self.save()
        result = self.run_cli("facet", "check")
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertNotIn("fenced-folder", result.stdout)
        self.assertNotIn("fenced-folder", result.stderr)
        self.assertEqual(result.stdout, "skill folder loose has no owner and is not exempt\n")

    def test_requested_member_fences_are_also_checked(self):
        fence = self.home / "custom-fence"
        fence.mkdir()
        config = json.loads((self.member / "compartments.json").read_text())
        config["fenced"] = [str(fence)]
        self.write("compartments.json", config)
        for command in (("list",), ("for", "methods"), ("load", "planner"), ("check",)):
            with self.subTest(command=command):
                result = self.run_cli("facet", *command, cwd=fence)
                self.assertEqual((result.returncode, result.stdout), (4, ""))
        self.refused(4, "facet", "check", "--skills-dir", str(fence))
        config["fenced"] = [str(self.member)]
        self.write("compartments.json", config)
        self.refused(4, "facet", "list")

    def test_bad_ids_and_compartments_print_nothing(self):
        self.refused(1, "facet", "load", "planner", "absent")
        for name in ("absent", "p:x/../unsorted", "p:x\\unsorted", ".", ".."):
            with self.subTest(name=name):
                self.refused(2, "facet", "load", "planner", "--compartment", name)

    def test_project_compartment_and_unsorted(self):
        self.text("compartments/p-example/facets/planner.md", "PROJECT-MARKER\n")
        self.assertIn("PROJECT-MARKER", self.success("facet", "load", "planner", "--compartment", "p:example"))
        config = json.loads((self.member / "compartments.json").read_text())
        config["compartments"]["unsorted"] = {"folders": ["~/quarantine"]}
        self.write("compartments.json", config)
        text = self.success("facet", "load", "planner", "--compartment", "unsorted")
        self.assertNotIn("unsorted-planner", text)

    def test_reserved_compartments_are_case_insensitive_without_map(self):
        member = json.loads((self.member / "member.json").read_text())
        member.pop("compartments", None)
        self.write("member.json", member)
        for name in ("Unsorted", "UNSORTED", "ALL"):
            self.text(f"compartments/{name}/facets/planner.md", "RESERVED-MARKER\n")
            with self.subTest(name=name):
                self.assertNotIn("RESERVED-MARKER", self.success(
                    "facet", "load", "planner", "--compartment", name))
        self.text("compartments/p-Unsorted/facets/planner.md", "PROJECT-UNSORTED\n")
        self.assertIn("PROJECT-UNSORTED", self.success(
            "facet", "load", "planner", "--compartment", "p:Unsorted"))

    def test_core_files_include_uppercase_markdown_only_directly(self):
        upper = (self.member / "facets/planner.md").rename(self.member / "facets/planner.MD")
        self.text("facets/nested/hidden.md", "NESTED\n")
        self.text("facets/ignored.txt", "OTHER\n")
        with patch.dict(os.environ, self.env):
            shim = crew
            self.assertEqual(shim.facet_core_files(self.member), sorted([
                upper, self.member / "facets/maker.md"]))

    def test_symlinks_at_every_compartment_level(self):
        for relative in ("compartments/alpha/facets/planner.md", "compartments/alpha/facets", "compartments/alpha"):
            with self.subTest(relative=relative):
                path = self.member / relative
                saved = path.with_name(path.name + "-saved")
                path.rename(saved)
                target = self.member / relative.replace("/alpha", "/beta")
                path.symlink_to(target, target_is_directory=target.is_dir())
                try:
                    self.refused(1, "facet", "load", "planner", "--cwd", "~/projects/alpha")
                finally:
                    path.unlink()
                    saved.rename(path)

    def test_decisions_symlink_is_refused(self):
        path = self.member / "decisions.md"
        target = path.rename(self.member / "decisions-saved.md")
        path.symlink_to(target)
        self.refused(1, "facet", "load", "planner")

    def test_missing_facets_config_keeps_exit_two(self):
        (self.member / "facets.json").unlink()
        self.refused(2, "facet", "list")

    def test_facets_config_symlink_is_refused(self):
        path = self.member / "facets.json"
        target = path.rename(self.member / "facets-saved.json")
        path.symlink_to(target)
        self.refused(1, "facet", "list")

    def test_shared_facet_cannot_link_into_another_compartment(self):
        path = self.member / "facets/planner.md"
        path.unlink()
        path.symlink_to(self.member / "compartments/beta/facets/planner.md")
        self.refused(1, "facet", "load", "planner", "--compartment", "alpha")

    def test_nonregular_file_and_late_refusal_are_atomic(self):
        path = self.member / "compartments/alpha/facets/maker.md"
        path.unlink()
        path.mkdir()
        self.refused(1, "facet", "load", "planner", "maker", "--compartment", "alpha")

    def test_clean_check_ignores_files_hidden_and_missing_owned_skills(self):
        (self.skills / "routing.toml").write_text("plain file")
        (self.skills / ".hidden").mkdir()
        (self.skills / "shared-work").mkdir()
        self.assertEqual(self.success("facet", "check"), "facet check: clean, 2 facets, 3 categories, 2 skills\n")

    def check_problem(self, expected):
        self.save()
        result = self.run_cli("facet", "check")
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn(expected, result.stdout.splitlines())

    def test_unowned_category(self):
        self.config["facets"]["maker"]["categories"] = []
        self.check_problem("unowned category: verification")

    def test_category_owned_twice(self):
        self.config["facets"]["maker"]["categories"].append("methods")
        self.check_problem("category methods owned by maker, planner")

    def test_unknown_category(self):
        self.config["facets"]["maker"]["categories"].append("unknown")
        self.check_problem("facet maker names unknown category unknown")

    def test_skill_owned_twice(self):
        self.config["facets"]["maker"]["skills"].append("plan-work")
        self.check_problem("skill plan-work owned by maker, planner")

    def test_skill_owned_and_exempt(self):
        self.config["exempt_skills"]["verify-work"] = "shared"
        self.check_problem("skill verify-work is both owned (maker) and exempt")

    def test_unowned_skill_folder(self):
        (self.skills / "unknown").mkdir()
        self.check_problem("skill folder unknown has no owner and is not exempt")

    def test_missing_skills_dir_and_override(self):
        result = self.run_cli("facet", "check", "--skills-dir", str(self.home / "missing"))
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("skills dir", result.stdout)
        self.assertIn("does not exist", result.stdout)

    def test_collects_sorted_problems(self):
        for name in ("zeta", "aaa"):
            (self.skills / name).mkdir()
        self.config["facets"]["maker"]["categories"] = ["zzz", "aaa"]
        self.save()
        result = self.run_cli("facet", "check")
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertEqual(result.stdout.splitlines(), [
            "unowned category: verification", "facet maker names unknown category aaa",
            "facet maker names unknown category zzz", "skill folder aaa has no owner and is not exempt",
            "skill folder zeta has no owner and is not exempt"])

    def test_invalid_config_is_one_line_exit_two(self):
        original = json.loads(json.dumps(self.config))
        for change in ({"version": 2}, {"version": True}, {"facets": {}}, {"facets": []},
                       {"facets": {"Bad/id": original["facets"]["maker"]}},
                       {"facets": {"maker": {"label": "", "categories": [], "skills": []}}},
                       {"facets": {"maker": {"label": "Maker", "categories": [1], "skills": []}}},
                       {"facets": {"maker": {"label": "Maker", "categories": [], "skills": "x"}}},
                       {"exempt_skills": {"x": ""}}, {"exempt_skills": []}):
            with self.subTest(change=change):
                self.write("facets.json", {**original, **change})
                result = self.refused(2, "facet", "list")
                self.assertEqual(len(result.stderr.splitlines()), 1)
        self.text("facets.json", "{broken\njson")
        self.assertEqual(len(self.refused(2, "facet", "list").stderr.splitlines()), 1)

    def test_control_characters_in_contract_are_refused(self):
        original = json.loads(json.dumps(self.config))
        for field in ("label", "categories", "skills", "exempt_skills"):
            for codepoint in (*range(0x20), 0x7f):
                with self.subTest(field=field, codepoint=codepoint):
                    self.config = json.loads(json.dumps(original))
                    value = "name" + chr(codepoint) + "suffix"
                    if field == "exempt_skills":
                        self.config[field] = {value: "shared"}
                        message = "exempt_skills names"
                    else:
                        self.config["facets"]["planner"][field] = value if field == "label" else [value]
                        message = f"facet planner {field}"
                    self.save()
                    result = self.refused(2, "facet", "list")
                    self.assertEqual(result.stderr, "crew_decisions: facets.json: " + message
                                     + " must not contain control characters\n")

    def test_contract_allows_spaces_and_non_ascii_letters(self):
        self.config["facets"]["planner"].update({
            "label": "Plan café", "categories": ["portée du projet"], "skills": ["réviser travail"]})
        self.config["exempt_skills"] = {"travail partagé": "shared"}
        self.save()
        self.assertEqual(crew.load_facets(self.member), self.config)

    def test_facet_type_checks_precede_control_character_checks(self):
        self.config["facets"]["planner"]["label"] = "Plan\n"
        self.config["facets"]["planner"]["skills"] = [1]
        self.save()
        result = self.refused(2, "facet", "list")
        self.assertEqual(result.stderr,
                         "crew_decisions: facets.json: facet planner skills must be a list of strings\n")

    def test_appended_files_keep_line_endings_verbatim(self):
        (self.member / "facets/planner.md").write_bytes(b"CORE-FIRST\r\nCORE-SECOND\r\n")
        result = subprocess.run(
            [sys.executable, str(SCRIPT), "--member", str(self.member / "member.json"), "facet", "load", "planner"],
            cwd=self.home, env=self.env, capture_output=True, timeout=60)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(result.stdout.endswith(b"CORE-FIRST\r\nCORE-SECOND\r\n"), result.stdout)

    def test_deeply_nested_config_is_one_line_exit_two(self):
        self.text("facets.json", "[" * 12000 + "]" * 12000)
        result = self.refused(2, "facet", "list")
        self.assertEqual(len(result.stderr.splitlines()), 1)

    def test_load_preserves_kinds_preamble(self):
        self.text("decisions.md", self.head + "## By kind of question\n\nPREAMBLE\n\n"
                  + "".join(self.sections))
        self.assertTrue(self.success("facet", "load", "planner").startswith(
            self.head + "## By kind of question\n\nPREAMBLE\n\n### scope\n"))

    def test_check_duplicate_category_within_facet(self):
        self.config["facets"]["planner"]["categories"].append("scope")
        self.check_problem("facet planner lists category scope twice")

    def test_check_duplicate_skill_within_facet(self):
        self.config["facets"]["maker"]["skills"].append("verify-work")
        self.check_problem("facet maker lists skill verify-work twice")

    def test_missing_kinds_heading(self):
        self.text("decisions.md", "# Decisions\n### scope\nnot in kinds\n")
        self.refused(1, "facet", "load", "planner")
        self.refused(1, "facet", "check")

    def test_core_files_and_explicit_file(self):
        self.assertEqual(crew.facet_core_files(self.member),
                         [self.member / "facets/maker.md", self.member / "facets/planner.md"])
        path = self.text("facets/blocked.md", "generic-blocked-term\n")
        block = self.text("blocks.txt", "generic-blocked-term\n")
        result = self.run_cli("core-check", "--file", str(path), "--block-list", str(block))
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn(":1: block-list\n", result.stdout)

    def test_template_map_and_load(self):
        self.write("member.json", {**self.template_member, "compartments": "compartments.json"})
        shutil.copyfile(REPO / "crew/_template/facets.json", self.member / "facets.json")
        self.text("decisions.md", self.template_decisions)
        taste = (REPO / "crew/_template/facets/planner.md").read_text()
        self.text("facets/planner.md", taste.replace("{{PRINCIPAL}}", "Sam").replace("{{NAME}}", "Ada"))
        self.assertEqual(self.success("facet", "check"), "facet check: clean, 5 facets, 13 categories, 0 skills\n")
        self.assertEqual(self.success("facet", "list"),
                         "planner\tPlanner\tscope, sequencing, go-no-go\n"
                         "maker\tMaker\tmethods, tooling, verification\n"
                         "writer\tWriter\tframing, writing-voice, communication\n"
                         "partner\tPartner\tcollaboration, compliance-ethics\n"
                         "generalist\tGeneralist\tplacement-naming, other\n")
        loaded = self.success("facet", "load", "planner")
        self.assertTrue(loaded.startswith(self.template_decisions))
        self.assertIn("# Sam as Planner: taste", loaded)

    def test_no_facets_leaves_other_commands_unchanged(self):
        before = [self.run_cli(*args) for args in (("where",), ("core-check",))]
        (self.member / "facets.json").unlink()
        result = self.refused(2, "facet", "list")
        self.assertEqual(len(result.stderr.splitlines()), 1)
        self.assertTrue(result.stderr.startswith("crew_decisions: facets.json: "))
        for args, expected in zip((("where",), ("core-check",)), before):
            actual = self.run_cli(*args)
            self.assertEqual(expected.returncode, 0, expected.stderr)
            self.assertEqual((actual.returncode, actual.stdout, actual.stderr),
                             (expected.returncode, expected.stdout, expected.stderr))

    def test_codebook_category_without_section_needs_owner(self):
        member = json.loads((self.member / "member.json").read_text())
        member["codebook"]["categories"].append("new-category")
        self.write("member.json", member)
        self.check_problem("unowned category: new-category")
        self.config["facets"]["maker"]["categories"].append("new-category")
        self.save()
        self.assertEqual(self.success("facet", "check"), "facet check: clean, 2 facets, 4 categories, 2 skills\n")

    def test_optional_skills_directory_and_override(self):
        self.config.pop("skills_dir")
        self.save()
        (self.skills / "unowned").mkdir()
        self.assertEqual(self.success("facet", "check"), "facet check: clean, 2 facets, 3 categories, 2 skills\n")
        result = self.run_cli("facet", "check", "--skills-dir", str(self.skills))
        self.assertEqual((result.returncode, result.stdout, result.stderr),
                         (1, "skill folder unowned has no owner and is not exempt\n", ""))
        self.config["skills_dir"] = ""
        self.save()
        self.assertEqual(self.refused(2, "facet", "check").stderr,
                         "crew_decisions: facets.json: skills_dir must be a non-empty string\n")

    def test_member_environment_and_function_without_member_folder(self):
        self.env["CREW_MEMBER"] = str(self.member / "member.json")
        result = self.run_cli("facet", "for", "scope", fixture=False)
        self.assertEqual((result.returncode, result.stdout, result.stderr), (0, "planner\n", ""))
        with patch.dict(os.environ, self.env):
            os.environ.pop("CREW_MEMBER", None)
            error = io.StringIO()
            with redirect_stderr(error):
                code = crew.main(["facet", "list"], member=self.template_member)
            self.assertEqual((code, error.getvalue()),
                             (2, "crew_decisions: facet: no member folder (--member or CREW_MEMBER)\n"))

    def test_function_api_returns_without_printing_and_combines_fences(self):
        with patch.dict(os.environ, self.env):
            member = crew.load_member(crew.read_member(self.member / "member.json"))
            hidden = self.skills / "hidden-skill"
            hidden.mkdir()
            second = json.loads((self.member / "compartments.json").read_text())
            second["fenced"] = [str(hidden)]
            self.write("second-map.json", second)
            self.write("second-member.json", {**self.template_member, "compartments": "second-map.json"})
            other = crew.load_member(crew.read_member(self.member / "second-member.json"))
            out, err = io.StringIO(), io.StringIO()
            with redirect_stdout(out), redirect_stderr(err):
                self.assertEqual(crew.facet_list(self.config),
                                 "planner\tPlanner\tscope, methods\nmaker\tMaker\tverification\n")
                self.assertEqual(crew.facet_for(self.config, "scope"), "planner\n")
                with self.assertRaisesRegex(crew.FacetError, "unknown category: absent"):
                    crew.facet_for(self.config, "absent")
                self.assertEqual(crew.facet_load(member, self.member, self.config, ["planner"], cwd=str(self.home)),
                                 self.head + "## By kind of question\n\n" + "".join(self.sections[1:]) + "\nCORE-planner\n")
                self.assertEqual(crew.facet_check(member, self.member, self.config,
                                                  fence_members=(member, other)),
                                 (0, "facet check: clean, 2 facets, 3 categories, 2 skills\n"))
                self.assertEqual(crew.facet_check(member, self.member, self.config),
                                 (1, "skill folder hidden-skill has no owner and is not exempt\n"))
                with self.assertRaises(crew.Fenced):
                    crew.facet_check(member, self.member, self.config, skills_dir=hidden,
                                     fence_members=(member, other))
            self.assertEqual((out.getvalue(), err.getvalue()), ("", ""))

    def test_nonregular_fifo_is_refused_without_blocking(self):
        path = self.member / "facets/maker.md"
        path.unlink()
        os.mkfifo(path)
        result = self.refused(1, "facet", "load", "planner", "maker")
        self.assertEqual(result.stderr, f"crew_decisions: not a regular file: {path}\n")

    def test_shared_and_compartments_roots_refuse_links(self):
        for relative in ("facets", "compartments"):
            path = self.member / relative
            saved = path.rename(path.with_name(path.name + "-saved"))
            path.symlink_to(saved, target_is_directory=True)
            try:
                result = self.refused(1, "facet", "load", "planner", "--compartment", "alpha")
                self.assertEqual(result.stderr, f"crew_decisions: refusing symlink: {path}\n")
            finally:
                path.unlink()
                saved.rename(path)


if __name__ == "__main__":
    unittest.main()
