import ast
import datetime
import html
import os
from pathlib import Path
import re
import tempfile
import time
import unittest


class LaneListTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.lines = Path(self.temp.name) / "lines"
        self.lines.mkdir()
        path = Path(__file__).with_name("build.py")
        tree = ast.parse(path.read_text(encoding="utf-8"))
        functions = [node for node in tree.body if isinstance(node, ast.FunctionDef) and node.name in {"lane_snapshot", "pool_ticket", "render_pool", "vdot", "vdots", "vlogo", "lpill", "gate_of"}]
        functions += [node for node in tree.body if isinstance(node, ast.Assign) and any(getattr(t, "id", "") in {"STOPS", "STOP_LABEL", "STOP_OF_STATE", "LOGO"} for t in node.targets)]
        self.context = {"datetime": datetime, "os": os, "re": re, "esc": html.escape, "GC": self.temp.name, "rendered_at": time.time(), "waiting_set": set(), "vendor_color": {}, "closed": set(), "holder": [], "run": {"merge_target": {}}}
        exec(compile(ast.Module(body=functions, type_ignores=[]), str(path), "exec"), self.context)
        self.lane = {"id": "test", "name": "Test A", "state": "assigned", "current": 503, "task": "Scoped check", "queue": [{"n": 1103, "label": "Seam plan"}, {"n": 1104, "label": "Camera edits", "state": "held"}], "recorded_at": datetime.datetime.now(datetime.timezone.utc).isoformat(), "mailbox": "from-test.md", "dispatch_id": "pool-test-503"}
        self.mailbox = self.lines / "from-test.md"

    def snapshot(self):
        return self.context["lane_snapshot"](self.lane)

    def render(self):
        return self.context["render_pool"]([self.lane])

    def test_assignment_does_not_pretend_to_be_working(self):
        self.mailbox.write_text("", encoding="utf-8")
        self.assertEqual(self.snapshot()[0], "assigned")
        self.assertIn("Awaiting ACK", self.render())

    def test_old_dispatch_acknowledgement_is_ignored(self):
        self.mailbox.write_text("ACK pool-old-503 START\n", encoding="utf-8")
        self.assertEqual(self.snapshot()[0], "assigned")

    def test_matching_acknowledgement_is_observed(self):
        self.mailbox.write_text("ACK pool-test-503 START\n", encoding="utf-8")
        self.assertEqual(self.snapshot()[0], "working")
        self.assertIn("Working", self.render())

    def test_return_preserves_whole_queue(self):
        self.mailbox.write_text("ACK pool-test-503 START\npool-test-503 RETURN\n", encoding="utf-8")
        self.assertEqual(self.snapshot()[0], "returned")
        self.assertIn("#1103", self.render())
        self.assertIn("#1104", self.render())
        self.assertIn("Queued: 2 — 1 held", self.render())

    def test_blocked_and_fifo_wait_are_distinct(self):
        self.mailbox.write_text("BLOCKED pool-test-503 no fresh chat\n", encoding="utf-8")
        self.assertEqual(self.snapshot()[0], "blocked")
        self.mailbox.write_text("ACK pool-test-503 START\n", encoding="utf-8")
        self.context["waiting_set"].add(503)
        self.assertEqual(self.snapshot()[0], "waiting")

    def test_old_tool_observation_is_unverified(self):
        self.lane.update(state="working", recorded_at="2001-01-01T00:00:00+00:00", mailbox="")
        self.assertEqual(self.snapshot()[0], "unverified")

    def test_text_cannot_inject_markup(self):
        self.lane["name"] = '<img src=x onerror="alert(1)">'
        self.assertNotIn("<img", self.render())
        self.assertIn("&lt;img", self.render())

    def test_minimal_number_pills_without_swimming_metaphor(self):
        page = self.render()
        self.assertNotIn("/issues/", page)
        self.assertNotIn("<a ", page)
        self.assertIn('class="pill s-prog"', page)
        self.assertIn('aria-label="Vendor lanes"', page)
        self.assertNotIn("<svg", page)
        self.assertNotIn("lane-water", page)
        self.assertNotIn(">Seam plan<", page)


if __name__ == "__main__":
    unittest.main()
