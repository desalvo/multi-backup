import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
import pymupdf as fitz
ROOT=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location("build_identity",ROOT/"scripts/document_build_identity.py")
m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
class Cover(unittest.TestCase):
    def setUp(self):
        self.info=m.identity()
    def test_revision_tracks_current_committed_checkpoint(self):
        events = m.git("show", "HEAD:.handoff/history.jsonl").splitlines()
        checkpoint = json.loads(events[-1])["id"]
        revision = checkpoint.rsplit("-", 1)[-1]
        if revision.startswith("r") and revision[1:].isdigit():
            self.assertEqual(self.info["revision"], revision)

    def test_appended_build_and_numeric_order(self):
        for log, expected in (
            ("## r612 old\n## r611 prior\n## r619 appended\n", "r619"),
            ("## r100 latest\n## r99 earlier\n## r12 older\n", "r100"),
            ("## r178 current\nsee r999\n### r1000 detail\n## r300beta\n", "r178"),
        ):
            self.assertEqual(m.development_revision(log), expected)
        for log in ("", "## draft\n## r20 older", "## r99beta"):
            with self.assertRaises(ValueError):
                m.development_revision(log)

    def test_exact_identity(self):
        self.assertRegex(self.info["build"],r"^0\.1\.0-r[0-9]+$")
        self.assertEqual(self.info["source_sha"],m.git("rev-parse","HEAD"))
        with self.assertRaises(ValueError):m.identity("0"*40)
        with self.assertRaises(ValueError):m.identity(document_date="1900-01-01")
    def test_visible_footer_both_languages_and_untouched_artwork(self):
        for lang in ("it","en"):
            with fitz.open() as doc:
                page=doc.new_page(width=595,height=842)
                page.insert_text((30,60),"Original artwork",fontsize=14)
                before=m.upper_render(page)
                m.add(page,self.info,lang)
                self.assertEqual(before,m.upper_render(page))
                self.assertIn(self.info["build"],m.verify(page,self.info,lang))
                wrong=dict(self.info,build="0.0.0-r1")
                with self.assertRaises(ValueError):m.verify(page,wrong,lang)
    def test_refuse_overlapping_text(self):
        with fitz.open() as doc:
            page=doc.new_page(width=595,height=842)
            page.insert_text((30,836),"Existing text",fontsize=8)
            with self.assertRaises(ValueError):m.add(page,self.info,"en")
    def test_file_roundtrip(self):
        with tempfile.TemporaryDirectory() as tmp:
            path=Path(tmp)/"guide.pdf"
            with fitz.open() as doc:
                doc.new_page(width=595,height=842)
                doc.new_page(width=595,height=842)
                doc.save(path)
            m.stamp_file(path,self.info,"en")
            with fitz.open(path) as doc:
                self.assertEqual(len(doc),2)
                m.verify(doc[0],self.info,"en")
                self.assertEqual(doc[1].get_text(),"")
if __name__=="__main__":unittest.main()
