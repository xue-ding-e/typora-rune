"""Exercise the debug editor from a disposable workspace, including file dialogs."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import traceback


ROOT = Path(__file__).resolve().parents[1]
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
EDITOR = TARGET / "debug" / ("typora-rune.exe" if os.name == "nt" else "typora-rune")
OUT = TARGET / "headless-e2e"
SPACED = "\n" * 4 + "asdasdd" + "\n" * 10 + "asd" + "\n" * 4 + "asd" + "\n" * 8

# Key-based targeting plus coordinates known to be inside a 1040 x 790 window.
SCALE_CASES = """
menu-hover-closed menu-hover-forward menu-hover-reverse menu-press-slide menu-toggle-close
menu-keyboard-wrap menu-keyboard-alt menu-submenu-blur menu-submenu-hover
menu-submenu-switch menu-submenu-escape blank-menu-escape blank-menu-outside
blank-menu-blur blank-footer-count blank-close-cancel blank-close-blur
theme-night-file theme-github-default menu-theme-apply theme-night-keyboard
theme-night-settings profile-night-draft quick-open-next tree-nested-reveal
tree-keyboard-folder context-menu-rename-stem context-menu-outside-close
compact-export compact-replace compact-menu-switch rune-markdown
page-italic page-source page-select-all page-return page-margin page-tooltip
""".split()


def scene_for(name):
    if name.startswith("page-"):
        return "restored"
    if name == "rune-markdown":
        return "guide"
    if name == "compact-replace":
        return "replace"
    if name == "compact-export":
        return "night"
    if name.startswith("profile-"):
        return "restored"
    if name.startswith("blank-"):
        return "blank"
    if name in ("theme-night-file", "theme-github-switch"):
        return "night"
    if name.startswith("rich-") or name == "menu-parity-list-shortcuts":
        return "rich-paragraph"
    if name.startswith(("block-", "italic-")) or name == "inline-math-e2e":
        return "block-edit-paragraph"
    if name.startswith("outline-"):
        return "guide-outline"
    if name.startswith("replace-"):
        return "replace"
    if name in ("wheel-guide", "wheel-math"):
        return name.split("-")[1]
    return "default"


def verify(name, tree, work):
    # Rune retains fading nodes for a short time after dismissal. They no
    # longer receive input and must not satisfy an assertion for a live UI.
    live = [e for e in tree["elements"] if not e.get("inert") and e["opacity"] > 0.1]
    nodes = {e["key"]: e for e in live if e.get("key")}
    labels = {e.get("label") for e in live if e["role"].startswith("menuitem")}
    texts = {e.get("text", "") for e in live}
    focus = next((e.get("key") for e in live if e.get("focused")), None)
    source = nodes.get("source-editor", {}).get("text") or ""
    menus = {k for k, e in nodes.items() if e["role"] == "menu"}
    panels = ["file", "edit", "paragraph", "format", "view", "themes", "help"]
    panel_labels = [
        {"新建", "打开…", "导出", "另存为…", "关闭"},
        {"剪切", "撤销", "智能标点", "查找和替换"},
        {"一级标题", "表格", "代码块", "引用", "任务列表"},
        {"加粗", "斜体", "内联公式", "清除样式"},
        {"大纲", "文件树", "源码模式", "字数统计窗口"},
        {"GitHub", "Newsprint", "Night", "Pixyll", "Whitey", "旧版配色"},
        {"项目主页", "反馈问题", "版本与下载", "快速入门"},
    ]
    menu_cases = {f"menu-parity-{i}": i for i in range(len(panels))}
    menu_cases.update({
        "view-menu": 4, "menu-hover-forward": 6, "menu-hover-reverse": 0,
        "menu-keyboard-right": 1, "menu-keyboard-wrap": 6, "menu-keyboard-alt": 4,
        "menu-submenu-switch": 3, "menu-submenu-escape": 0,
        "menu-press-slide": 4, "menu-escape-reopen": 3, "menu-inert-hover": 1,
        "menu-settings-return": 5, "compact-menu-switch": 6,
    })
    def saved():
        return (work / "scratch/result.md").read_text(encoding="utf-8")

    def prefs():
        return (work / "profile/prefs.ini").read_text(encoding="utf-8").splitlines()

    if name == "page-source":
        assert focus == "source-editor" and "sidebar" not in nodes
        assert "footer-sidebar" not in nodes and "退出源代码模式" in texts
        assert source == SPACED.replace("asd\n" + "\n" * 7, "*asd*\n" + "\n" * 7)
        assert nodes[focus]["selection"] == [33, 33]
        # Decoration nodes are deliberately pointer-transparent.
        paint = {e["key"]: e for e in tree["elements"] if e.get("key") and e["opacity"] > 0.1}
        for line in (1, 10, 19, 20, 27):
            assert f"source-number-{line}" in paint
        assert "source-number-18" not in paint
        assert abs(paint["source-number-19"]["rect"][1] - paint["source-active-line"]["rect"][1]) < 1
        left, _, width, _ = nodes[focus]["rect"]
        assert left > 45 and left + width <= tree["viewport"][0] - 24
    elif name == "page-italic":
        assert focus == "writing-editor" and nodes[focus]["selection"] == [33, 33]
        assert nodes[focus]["text"].endswith("*asd*" + "\n" * 8)
        assert nodes[focus]["text"].count("*asd*") == 1
    elif name == "page-return":
        expected = SPACED[:15] + "\n\n  新行  \n" + SPACED[15:]
        assert (work / "scratch/spacing.md").read_bytes() == expected.encode()
        assert source == expected and focus == "source-editor"
    elif name == "page-select-all":
        assert source == "只留下这一段" and focus == "source-editor"
    elif name == "page-margin":
        assert not focus and "block-editor" not in nodes and "source-editor" not in nodes
        assert "first!" in texts and "second" in texts
    elif name == "page-tooltip":
        assert "footer-tooltip" in {e.get("key") for e in tree["elements"]}
        assert any(e.get("text") == "启用源代码模式" and e["opacity"] > 0.8 for e in tree["elements"])
    elif name == "rune-markdown":
        assert nodes["heading-0"]["text"] == "~原文~ 与 删除"
        assert {"说明", "甲\n乙", "丙"} <= texts
    elif name == "compact-replace":
        assert "替换：已全部替换 3 处" in texts
        for key in ("find-input", "replace-input", "replace-all", "find-close"):
            x, _, w, _ = nodes[key]["rect"]
            assert x >= nodes["sidebar"]["rect"][2] and x + w <= tree["viewport"][0], key
    elif name == "compact-export":
        assert "submenu-export-sub-menu" in menus and "PDF…" in labels
        for key in ("submenu-export", "submenu-export-sub-menu"):
            x, y, w, h = nodes[key]["rect"]
            assert x >= 0 and y >= 0 and x + w <= tree["viewport"][0] + 1
            assert y + h <= tree["viewport"][1] + 1, f"{key} cut off"
    elif name == "compact-file-scroll":
        assert menus == {"edit-menu", "submenu-find-sub-menu"}
        assert {"查找", "替换", "查找上一个"} <= labels
    elif name in ("tree-nested-collapse", "tree-nested-restore", "tree-nested-reveal"):
        revealed = name == "tree-nested-reveal"
        assert {"group-a", "group-b", "group-空目录"} <= nodes.keys()
        assert ("file-5" in nodes) == revealed and ("file-6" in nodes) != revealed
        assert ("group-a/笔记" in nodes) == (name != "tree-nested-restore")
        assert nodes["file-5" if revealed else "file-6"]["role"] == "treeitem"
    elif name == "tree-nested-list":
        assert "group-a" not in nodes and {"file-5", "file-6"} <= nodes.keys()
        assert all(nodes[k]["rect"][3] >= 90 for k in ("file-5", "file-6"))
    elif name == "tree-nested-create":
        path = work / "scratch/tree/b/笔记/新建文件夹/未命名.md"
        assert path.read_text(encoding="utf-8") == "新建内容"
        assert "group-b/笔记/新建文件夹" in nodes
    elif name == "tree-keyboard-rename":
        path = work / "scratch/tree/b/笔记/明天.md"
        assert path.read_text(encoding="utf-8") == "b"
        assert (work / "scratch/tree/a/笔记/今天.md").is_file()
    elif name == "tree-keyboard-folder":
        assert focus == "group-a/笔记" and not nodes[focus]["expanded"]
        assert "file-5" not in nodes and "file-6" in nodes
    elif name in menu_cases:
        i = menu_cases[name]
        assert menus == {panels[i] + "-menu"}, f"unexpected menus {menus}"
        assert nodes[f"menu-item-{i}"]["expanded"]
        assert panel_labels[i] <= labels, f"missing items {panel_labels[i] - labels}"
        if name == "menu-inert-hover":
            assert nodes["edit-item3"]["disabled"] and not nodes["edit-item3"]["focused"]
    elif name in ("menu-hover-closed", "menu-toggle-close", "menu-submenu-blur",
                  "menu-outside-close", "menu-secondary-outside", "menu-blur-not-touch",
                  "menu-about-escape", "settings-escape"):
        assert not menus and not any(e["role"] == "dialog" for e in live), "popup stayed open"
        assert not any(e.get("expanded") for k, e in nodes.items() if k.startswith("menu-item-"))
    elif name == "menu-submenu-hover":
        assert menus == {"file-menu", "submenu-export-sub-menu"}, menus
        assert {"HTML…", "PDF…", "页面设置…"} <= labels, "missing export options"
    elif name == "recent-menu":
        assert "submenu-recent-sub-menu" in menus and "notes.md" in labels
    elif name in ("theme-github-default", "theme-github-switch", "menu-theme-apply",
                  "theme-night-settings", "theme-night-file", "theme-night-keyboard"):
        night = name not in ("theme-github-default", "theme-github-switch")
        assert nodes["typora-root"]["fill"] == ("#363b40ff" if night else "#ffffffff")
        assert nodes["sidebar"]["fill"] == ("#2e3033ff" if night else "#fafafaff")
        assert nodes["heading-0"]["color"] == ("#dededeff" if night else "#333333ff")
        if name == "theme-night-file":
            assert nodes["file-menu"]["fill"] == "#1f1f1fff"
            assert nodes["file-menu"]["rect"][0] == 0
        elif name != "theme-github-default":
            assert not menus and "settings-dialog" not in nodes
            assert ("theme=night" if night else "theme=github") in prefs()
    elif name in ("theme-newsprint", "theme-pixyll", "theme-whitey"):
        theme = name.split("-")[1]
        assert f"theme={theme}" in prefs() and not menus
        assert nodes["typora-root"]["fill"] == ("#f3f2eeff" if theme == "newsprint" else "#ffffffff")
        expected = {"newsprint": 30, "pixyll": 32, "whitey": 57}[theme]
        assert nodes["heading-0"]["textStyle"]["size"] == expected
        assert nodes["edit-block-10"]["color"] == ("#1f0909ff" if theme == "newsprint" else "#333333ff")
    elif name == "blank-footer-count":
        assert "word-count-dialog" in nodes and "3" in texts
    elif name.startswith("profile-"):
        night = name.startswith("profile-night")
        assert nodes["typora-root"]["fill"] == ("#363b40ff" if night else "#ffffffff")
        assert nodes["sidebar"]["fill"] == ("#2e3033ff" if night else "#fafafaff")
        if name == "profile-night-draft":
            assert any("重启后仍能看到" in text for text in texts)
        assert not menus
    elif name in ("blank-source-toggle", "blank-source-undo", "blank-source-find", "blank-menu-source-toggle"):
        expected = {"blank-source-toggle": "首甲乙尾", "blank-source-undo": "首尾",
                    "blank-source-find": "复试", "blank-menu-source-toggle": "首中尾"}[name]
        assert source == expected and focus == "source-editor", (source, focus)
    elif name == "blank-find-reenter":
        assert focus == "sidebar-find-input" and nodes[focus]["text"] == "试"
    elif name == "blank-menu-invoke-find":
        assert not menus and focus == "sidebar-find-input" and nodes[focus]["text"] == "边"
    elif name == "blank-save-reopen":
        assert (work / "scratch/save.md").read_text(encoding="utf-8") == "往返测试"
        assert source == "往返测试", "reopening the closed file lost text"
    elif name == "blank-close-blur":
        assert "close-document-dialog" in nodes and "close-save" in nodes
    elif name in ("blank-menu-escape", "blank-menu-outside", "blank-menu-blur", "blank-location-blur",
                  "blank-quick-escape", "blank-search-escape", "blank-close-cancel", "blank-word-count-escape"):
        assert not menus and focus == "writing-editor", f"focus went to {focus}"
        assert nodes[focus]["text"] == "前中后", "the first input after dismissal missed the caret"
    elif name == "rich-format-italic-source":
        assert source == "*hello 世界*", "Ctrl+I did not persist italic Markdown"
    elif name == "menu-parity-list-shortcuts":
        assert source == "1. hello 世界", "ordered-list shortcut failed"
    elif name == "block-cancel":
        assert "KEEP" in source, "Escape discarded unsaved text"
    elif name == "block-commit":
        assert " TEST" in saved() and "block-editor" not in nodes
    elif name in ("click-edit-bold", "block-format-bold"):
        edit = nodes["block-editor"]
        assert edit["selection"] == [0, len(edit["text"].encode())] and "已加粗" in texts
    elif name == "click-edit":
        assert focus == "block-editor" and "fn main()" in nodes[focus]["text"]
    elif name == "block-switch":
        assert "fn main()" in nodes["block-editor"]["text"]
        assert "// inline block edit" in nodes["block-editor"]["text"]
    elif name == "block-format-commit":
        assert "**更多内容请访问 [" in saved() and "。**" in saved()
    elif name == "block-format-heading":
        assert nodes["block-editor"]["text"].startswith("# 更多内容请访问")
    elif name == "block-format-heading-commit":
        assert "# 更多内容请访问 [" in saved() and "heading-4" in nodes
    elif name == "rich-format-italic-commit":
        assert saved() == "*hello 世界*" and "hello 世界" in texts
    elif name == "inline-math-e2e":
        assert "。$E=mc^2$" in saved() and not menus, "formula input lost focus"
    elif name in ("italic-empty", "italic-undo"):
        assert ("。*abc*" if name == "italic-empty" else "。abc") in saved()
    elif name == "insert-image-e2e":
        assert "assets/river-at-dawn.png" in saved()
        assert (work / "scratch/image/assets/river-at-dawn.png").read_bytes() == (
            work / "fixtures/assets/river-at-dawn.png").read_bytes()
    elif name == "menu-word-count":
        assert "word-count-dialog" in nodes, "missing word count dialog"
    elif name == "sidebar-outline-find":
        assert nodes["sidebar-find-input"]["text"] == "代码", "search did not receive input"
        assert "outline-2" in nodes and "outline-0" not in nodes, "heading filter failed"
    elif name == "sidebar-outline-dismiss":
        assert "sidebar-find-input" not in nodes, "outline search still visible"
        assert all(f"outline-{i}" in nodes for i in range(4)), "outline not restored"
    elif name == "sidebar-files-find":
        assert nodes["sidebar-find-input"]["text"] == "写作", "file search did not receive input"
        assert "tab-查找" in nodes and "file-tree" in nodes, "search replaced the file list"
    elif name == "context-menu-properties":
        assert "properties-dialog" in nodes, "missing file properties"
    elif name == "context-menu-rename-open":
        assert "rename-input" in nodes, "missing rename field"
    elif name == "context-menu-file":
        assert menus == {"context-menu"} and {"ctx-open", "ctx-delete", "ctx-rename"} <= nodes.keys()
    elif name == "context-menu-rename-e2e":
        assert (work / "scratch/rename/docs/index.md").is_file(), "renamed file missing"
        assert not (work / "scratch/rename/docs/workflow.md").exists()
    elif name in ("context-menu-rename-stem", "context-menu-duplicate"):
        original = work / "scratch/rename/docs/workflow.md"
        duplicate = name.endswith("duplicate")
        target = original.with_name("workflow - 副本.md" if duplicate else "新名字.md")
        assert target.read_bytes() == (work / "fixtures/workspace-demo/docs/workflow.md").read_bytes()
        assert original.exists() == duplicate
    elif name == "context-menu-rename-error":
        assert "rename-dialog" in nodes and any("文件名不能为空" in v for v in texts)
        assert (work / "scratch/rename/docs/workflow.md").is_file()
    elif name == "context-menu-new-file":
        assert (work / "scratch/rename/未命名.md").read_text(encoding="utf-8") == "新笔记"
        assert (work / "scratch/rename/README.md").read_bytes() == (
            work / "fixtures/workspace-demo/README.md").read_bytes()
        assert any("新输入" in f.read_text(encoding="utf-8")
                   for f in (work / "profile/drafts").glob("*.md"))
    elif name == "context-menu-new-folder":
        assert not menus and "group-新建文件夹" in nodes and (work / "scratch/rename/新建文件夹").is_dir()
    elif name == "context-menu-list":
        assert not menus and "group-docs" not in nodes and "file-6" in nodes
    elif name in ("context-menu-escape", "context-menu-blur", "context-menu-outside-close",
                  "context-menu-top-outside", "context-menu-delete-cancel", "context-menu-rename-cancel"):
        assert not menus and not {"rename-dialog", "delete-dialog"} & nodes.keys()
        assert (work / "fixtures/workspace-demo/docs/workflow.md").is_file()
    elif name in ("find-type-next", "find-type-previous"):
        assert nodes["sidebar-find-input"]["text"] == "Typora"
        expected = 3 if name.endswith("previous") else 2
        assert f"查找：第 {expected}/3 处匹配" in texts
    elif name == "find-replace-escape":
        assert not {"find-bar", "replace-input"} & nodes.keys()
    elif name in ("replace-one", "replace-all"):
        remaining = [k for k in nodes if k.startswith("find-match-")]
        assert len(remaining) == (2 if name == "replace-one" else 0)
        assert any("已替换 1 处" in v or "已全部替换 3 处" in v for v in texts)
    elif name in ("open-workspace", "open-workspace-readme"):
        assert {"file-5", "file-6", "file-7", "group-docs"} <= nodes.keys()
        assert nodes["heading-0"]["text"] == ("沿河而行" if name.endswith("readme") else "写作流程")
    elif name == "workspace-collapse":
        assert "group-docs" in nodes and "file-6" not in nodes and "file-7" in nodes
    elif name in ("root-collapse", "root-collapse-toggle"):
        assert "workspace-root" in nodes
        assert ("file-1" in nodes) == name.endswith("toggle")
    elif name in ("outline-nav", "outline-guide-nav"):
        title = "表格示例" if name == "outline-guide-nav" else "有序与无序列表"
        assert f"已定位：{title}" in texts
    elif name in ("wheel-guide", "wheel-math"):
        assert nodes["heading-0"]["rect"][1] < 0, "editor did not scroll"
    elif name in ("prefs-change", "sidebar-resize"):
        width = 372 if name == "prefs-change" else 392
        assert nodes["sidebar"]["rect"][2] == width
        assert f"sidebar_width={width}.0" in prefs()
        if name == "prefs-change":
            assert "theme=reed" in prefs()
    elif name in ("quick-open", "quick-open-no-result"):
        assert focus == "quick-open-input"
        if name == "quick-open":
            assert "markdown-guide.md" in nodes["quick-hit-0"]["label"]
            assert "quick-hit-1" not in nodes
        else:
            assert "quick-hit-0" not in nodes
    elif name in ("quick-open-next", "quick-open-outside"):
        assert "quick-open-panel" not in nodes
        assert nodes["heading-0"]["text"] == ("Markdown 语法指南" if name.endswith("next") else "Typora Rune")
    elif name == "workspace-search":
        assert nodes["workspace-search-input"]["text"] == "工作区"
        assert "README.md" in nodes["search-hit-0"]["label"] and "search-hit-3" in nodes
    elif name in ("workspace-search-open", "workspace-search-open-readme",
                  "workspace-search-open-point", "context-menu-search-keyboard"):
        assert "workspace-search-panel" not in nodes and nodes["sidebar-find-input"]["text"] == "工作区"
        line = {"workspace-search-open-readme": 26, "context-menu-search-keyboard": 21}.get(name, 19)
        assert f"已在工作区中定位：README.md 第 {line} 行" in texts
    elif name.startswith("settings-"):
        assert "settings-dialog" in nodes
        if name.startswith("settings-editor"):
            assert "18 px" in texts
            assert ("1.3×" if name.endswith("spacing") else "1.0×") in texts
        else:
            control = {"settings-general": "settings-theme-night", "settings-image": "settings-image-assets",
                       "settings-export": "settings-export-follow-theme"}[name]
            assert control in nodes
    elif name == "sidebar-files-dismiss":
        assert "sidebar-find-input" not in nodes, "document search still visible"
        assert {"tab-大纲", "file-tree", "file-1"} <= nodes.keys(), "missing file list"
    else:
        raise AssertionError(f"no result assertion defined for {name}")


def capture(name, scene, script, work, out, matrix_scale):
    events = json.loads(script.read_text(encoding="utf-8"))
    # Include the last event even in scripts longer than one second.
    end = max((e["t"] + e.get("dur", 0) + max(0, len(e.get("text", "")) - 1)
               * e.get("every", 0.035) for e in events), default=0)
    at = os.environ.get("HEADLESS_AT", str(max(1.0, end + 0.35)))
    compact = name.startswith("compact-")
    if matrix_scale:
        size, scale = "1040x790", matrix_scale
    elif name.startswith("page-"):
        size, scale = "610x1030", "1.25"
    else:
        width = os.environ.get("HEADLESS_WIDTH", "860" if compact else "2115")
        height = os.environ.get("HEADLESS_HEIGHT", "560" if compact else "1225")
        size = f"{width}x{height}"
        scale = os.environ.get("HEADLESS_SCALE", "1.25" if compact else "1")
    log, snap, tree = (out / f"{name}.{ext}" for ext in ("log", "png", "json"))
    env = dict(os.environ, TYPORA_RUNE_HOME=str(work / "profile"),
               TYPORA_RUNE_FIXTURES=str(work / "fixtures"))
    for old in (snap, tree):
        old.unlink(missing_ok=True)
    args = [EDITOR, "--rune-scene", scene, "--rune-script", script, "--rune-snap", snap,
            "--rune-tree", tree, "--rune-size", size, "--rune-scale", scale,
            "--rune-at", at, "--rune-settle"]
    if name == "rune-markdown":
        # Exercise the inline spelling and ensure neither parser consumes trailing flags.
        args[1:3] = [f"--rune-scene={scene}"]
        args.extend(["--", "--scene", "blank", "--version"])
    with log.open("wb") as output:
        subprocess.run(
            args,
            env=env, cwd=work, stdout=output, stderr=subprocess.STDOUT, check=True, timeout=120,
        )
    with snap.open("rb") as png:
        assert png.read(8) == b"\x89PNG\r\n\x1a\n", "missing PNG capture"
    data = json.loads(tree.read_text(encoding="utf-8"))
    assert abs(data["scale"] - float(scale)) < 0.001, "unexpected display scale"
    assert data["viewport"] == [int(v) for v in size.split("x")], "unexpected viewport"
    return data


def run(script, work, out, matrix_scale):
    name = script.stem
    if name.startswith("page-"):
        (work / "profile").mkdir()
        (work / "profile/prefs.ini").write_text("theme=night\nsidebar_open=0\n", encoding="utf-8")
        body = "first\n\nsecond" if name in ("page-margin", "page-select-all") else SPACED
        (work / "scratch/spacing.md").write_bytes(body.encode())
    if name == "rune-markdown":
        (work / "fixtures/markdown-guide.md").write_text(
            "# ~原文~ 与 ~~删除~~\n\n说明\n列名 | 值\n--- | ---\n甲<BR />乙 | 丙\n",
            encoding="utf-8",
        )
    if name.startswith("tree-"):
        root = work / "scratch/tree"
        for branch in ("a", "b"):
            directory = root / branch / "笔记"
            directory.mkdir(parents=True)
            (directory / "今天.md").write_text(branch, encoding="utf-8")
        (root / "空目录").mkdir()
    if name in ("profile-night-existing", "profile-github-existing"):
        theme = name.split("-")[1]
        (work / "profile").mkdir()
        (work / "profile/prefs.ini").write_text(f"theme={theme}\n", encoding="utf-8")
    verify(name, capture(name, scene_for(name), script, work, out, matrix_scale), work)
    if name in ("profile-night-draft", "profile-github-reset"):
        # Launch another editor process with the same disposable preferences.
        empty = work / "restart.json"
        empty.write_text("[]\n", encoding="utf-8")
        verify(name, capture(name + "-restart", "restored", empty, work, out, matrix_scale), work)


def main():
    if not EDITOR.is_file():
        sys.exit(f"Missing {EDITOR}. Run cargo build --locked first.")
    if not __debug__:
        sys.exit("Run without -O to enable UI assertions.")
    cases = {p.stem: p for p in sorted((ROOT / "tests/headless").glob("*.json"))}
    matrix = sys.argv[1:] == ["--matrix"]
    names = SCALE_CASES if matrix else sys.argv[1:] or list(cases)
    if not names or set(names) - cases.keys():
        sys.exit("Specify --matrix or headless script names without the .json extension.")
    scales = ["1.25", "1.5", "2"] if matrix else [None]
    failed = sum(run_cases(cases, names, scale) for scale in scales)
    print(f"TOTAL={len(names) * len(scales)} FAILED={failed}")
    return int(failed != 0)


def run_cases(cases, names, scale):
    out = OUT / f"scale-{scale}" if scale else OUT
    out.mkdir(parents=True, exist_ok=True)
    if scale:
        print(f"SCALE={scale}", flush=True)
    failed = 0
    for name in names:
        with tempfile.TemporaryDirectory(prefix="work-", dir=out) as tmp:
            work = Path(tmp)
            shutil.copytree(ROOT / "fixtures", work / "fixtures")
            shutil.copytree(ROOT / "fixtures/workspace-demo", work / "scratch/rename")
            (work / "scratch/image").mkdir()
            (work / "scratch/image/notes.md").write_text("# Notes\n", encoding="utf-8")
            try:
                run(cases[name], work, out, scale)
                print(f"PASS {name}", flush=True)
            except (OSError, ValueError, KeyError, AssertionError, subprocess.SubprocessError) as exc:
                failed += 1
                line = traceback.extract_tb(exc.__traceback__)[-1]
                print(f"FAIL {name} at {line.lineno}: {exc or line.line}", flush=True)
                log = out / f"{name}.log"
                if log.exists():
                    print("\n".join(log.read_text(encoding="utf-8", errors="replace").splitlines()[-6:]))
    return failed


if __name__ == "__main__":
    sys.exit(main())
