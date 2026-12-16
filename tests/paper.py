"""Windows CLI and MCP acceptance test for existing form 3 stamps.

Run with Python, the CADBereit executable and a prepared DWG. The supplied
drawing must contain AP_STAMP_F3 on План (01 of 04) and Санузлы. Only a
temporary copy is passed to the executable. AutoCAD must be running.
"""
import json
from pathlib import Path
import shutil
import sys
import tempfile

from autocad import digest, mcp, run


PAGES = [
    dict(layout="План", fields=dict(TITLE="План этажа", TITLE_LINE2="")),
    dict(layout="Санузлы", fields=dict(TITLE="Санузлы", TITLE_LINE2="")),
]
BOOK = dict(mode="update", pages=PAGES, shared=dict(CODE="ТЕСТ-01"),
            number_from=7, digits=3, total=8)


def verify_report(reply, committed):
    assert reply.get("verified") is True, reply.get("error")
    assert reply["committed"] is committed and reply["audit"] == 0
    expected = [(p["layout"], f"{i:03}", "", p["fields"]["TITLE"])
                for i, p in enumerate(PAGES, 7)]
    assert [(p["layout"], p["number"], p["total"], p["title"])
            for p in reply["pages"]] == expected, reply["pages"]


def exercise(exe, fixture, base):
    root = base / "Workspace"
    root.mkdir()
    src, dst, pdf = "input.dwg", "Альбом 7.dwg", "Альбом 7.pdf"
    before = digest(fixture)
    shutil.copyfile(fixture, root / src)
    manifest = root / "book.json"
    manifest.write_text(json.dumps(BOOK, ensure_ascii=False), encoding="utf-8")

    def stamps(name, sha):
        # A separate native read checks the actual ATTRIB values, including
        # fields on sheets that were not named in the manifest.
        scan, = mcp(exe, root, True, [dict(action="scan", drawing=name, type="INSERT",
                                         block="AP_STAMP_F3", limit=100)])
        assert scan["sha256"].lower() == sha and scan["total"] == len(scan["entities"])
        rows = {}
        for ref in scan["entities"]:
            layout = ref["layout"]
            assert layout not in rows
            attrs = {a["tag"]: a["text"] for a in ref["attributes"]}
            assert len(attrs) == len(ref["attributes"])
            rows[layout] = (ref["handle"], attrs)
        return rows

    original = stamps(src, before)
    first = original["План"][1]
    assert first["NUMBER"] == "01" and first["TOTAL"] == "04" and "Санузлы" in original
    preview = run(exe, root, "autocad", "sheets", src, "--manifest", manifest.name, "--dry-run")
    verify_report(preview, False)
    assert digest(root / src) == before and not (root / dst).exists()
    print("CLI dry run verified", flush=True)

    job = dict(action="sheets", drawing=src, source_sha256=before, book=BOOK)
    publish = dict(job, out=dst, pdf=pdf)
    missing = dict(BOOK, pages=[PAGES[0], dict(PAGES[1], layout="Нет такого листа")])
    invalid = dict(BOOK, shared=dict(CODE="ТЕСТ\n01"))
    stale = ("1" if before.startswith("0") else "0") + before[1:]
    rejected = [
        dict(publish, source_sha256=stale),
        dict(publish, out="../outside.dwg"),
        dict(publish, pdf="../outside.pdf"),
        dict(publish, out=src),
        dict(publish, book=missing),
        dict(publish, book=invalid),
    ]
    for reply in mcp(exe, root, True, rejected):
        assert reply["error"]["code"] and not reply.get("committed"), reply
    assert set(base.rglob("*.dwg")) == {root / src} and not list(base.rglob("*.pdf"))
    assert digest(root / src) == before
    print("Revision, output paths, missing layout and invalid text rejected", flush=True)

    saved, = mcp(exe, root, True, [publish])
    verify_report(saved, True)
    after = digest(root / dst)
    assert before != after == saved["output_sha256"].lower()
    assert (root / pdf).read_bytes().startswith(b"%PDF-")
    pdf_hash = digest(root / pdf)
    expected = original.copy()
    for number, page in enumerate(PAGES, 7):
        layout = page["layout"]
        handle, old = original[layout]
        fields = dict(old, **BOOK["shared"], **page["fields"], NUMBER=f"{number:03}", TOTAL="")
        expected[layout] = (handle, fields)
    assert stamps(dst, after) == expected

    review = dict(action="sheets", drawing=dst, source_sha256=after,
                  book=dict(mode="check", pages=[dict(layout="План", fields=BOOK["shared"])]))
    result, = mcp(exe, root, True, [review])
    assert result.get("verified") is True and result["committed"] is False, result.get("error")
    # Each existing destination must independently prevent a partial issue.
    for reply in mcp(exe, root, True, [dict(publish, pdf="partial.pdf"),
                                      dict(publish, out="partial.dwg")]):
        assert reply["error"]["code"] and not reply.get("committed"), reply
    assert not (root / "partial.pdf").exists() and not (root / "partial.dwg").exists()
    assert digest(root / dst) == after and digest(root / pdf) == pdf_hash
    assert digest(fixture) == digest(root / src) == before
    print("MCP sheets 007 and 008, independent reread, PDF, check and overwrite guards OK")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run without -O")
    with tempfile.TemporaryDirectory() as tmp:
        exercise(Path(sys.argv[1]).resolve(strict=True), Path(sys.argv[2]).resolve(strict=True),
                 Path(tmp).resolve())
