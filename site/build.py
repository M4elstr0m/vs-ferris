#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
# Copyright (c) 2026 M4elstr0m
"""Builds the website: the book from site/pages and docs/guide.md, and the API reference.

The result is in target/site-out. With --publish it also replaces the content of the gh-pages
worktree at target/site, ready to commit there. Needs mdbook and the game.
"""

import argparse
import html.parser
import os
import pathlib
import re
import shutil
import subprocess
import sys
import urllib.parse

ROOT = pathlib.Path(__file__).resolve().parent.parent
SITE = ROOT / "site"
STAGE = ROOT / "target" / "site-book"
OUT = ROOT / "target" / "site-out"
DOC = ROOT / "target" / "site-doc"
PAGES_WORKTREE = ROOT / "target" / "site"
REPOSITORY = "https://github.com/M4elstr0m/vs-ferris"
INCLUDE = re.compile(r"\{\{#include ROOT/([^ :}]+)(?::(\w+))?(?: id=(\w+))?\}\}")
MARKER = re.compile(r"^\s*// ANCHOR(_END)?: (\w+)$")


def fail(message):
    sys.exit(f"site: {message}")


def included(match):
    path, anchor, mod_id = match.groups()
    lines = (ROOT / path).read_text().splitlines()
    if anchor:
        try:
            start = lines.index(f"// ANCHOR: {anchor}")
            end = lines.index(f"// ANCHOR_END: {anchor}")
        except ValueError:
            fail(f"{path} has no anchor {anchor}")
        lines = lines[start + 1 : end]
    text = "\n".join(line for line in lines if not MARKER.match(line)).strip("\n")
    return text.replace("$id", mod_id) if mod_id else text


def slug(heading):
    kept = re.sub(r"[^\w\- ]", "", heading.strip().lower())
    return kept.replace(" ", "-")


def guide_sections():
    """The guide's `##` sections as (title, lines), leaving headings inside code alone."""
    sections, fenced = [], False
    for line in (ROOT / "docs" / "guide.md").read_text().splitlines():
        if line.startswith("```"):
            fenced = not fenced
        if not fenced and line.startswith("## "):
            sections.append((line[3:].strip(), []))
        elif sections:
            sections[-1][1].append(line)
    return sections


def split_guide(folder):
    sections = guide_sections()
    anchors = {}
    for title, lines in sections:
        page = f"{slug(title)}.md"
        anchors[slug(title)] = page
        for line in lines:
            if line.startswith("### "):
                anchors[slug(line[4:])] = f"{page}#{slug(line[4:])}"

    def anchored(match):
        target = anchors.get(match.group(1))
        return f"]({target})" if target else fail(f"the guide links to #{match.group(1)}")

    folder.mkdir(parents=True)
    contents = []
    for title, lines in sections:
        body, fenced = [], False
        for line in lines:
            if line.startswith("```"):
                fenced = not fenced
            elif not fenced:
                line = re.sub(r"^##(#+) ", r"#\1 ", line)
                line = re.sub(r"\]\(#([\w-]+)\)", anchored, line)
                line = line.replace("](../", f"]({REPOSITORY}/blob/main/")
            body.append(line)
        (folder / f"{slug(title)}.md").write_text(f"# {title}\n" + "\n".join(body) + "\n")
        contents.append(f"- [{title}](guide/{slug(title)}.md)")
    return "\n".join(contents)


def build_book():
    shutil.rmtree(STAGE, ignore_errors=True)
    source = STAGE / "src"
    source.mkdir(parents=True)
    shutil.copy(SITE / "book.toml", STAGE / "book.toml")
    shutil.copytree(SITE / "theme", STAGE / "theme")
    for page in (SITE / "pages").glob("*.md"):
        (source / page.name).write_text(INCLUDE.sub(included, page.read_text()))
    guide = split_guide(source / "guide")
    summary = (SITE / "SUMMARY.md").read_text().replace("{guide}", guide)
    (source / "SUMMARY.md").write_text(summary)
    shutil.rmtree(OUT, ignore_errors=True)
    subprocess.run(["mdbook", "build", STAGE, "--dest-dir", OUT], check=True)


def build_reference():
    """The API and what vs-ferris adds, without the game's content mods: they would not fit."""
    shutil.rmtree(DOC / "doc", ignore_errors=True)
    environment = dict(os.environ, RUSTDOCFLAGS="--cfg vsferris_site", CARGO_TARGET_DIR=str(DOC))
    command = ["cargo", "doc", "--no-deps", "--package", "vsferris", "--no-default-features"]
    subprocess.run(command, cwd=ROOT, env=environment, check=True)
    shutil.copytree(DOC / "doc", OUT / "api", ignore=shutil.ignore_patterns(".lock"))


class Links(html.parser.HTMLParser):
    def __init__(self):
        super().__init__()
        self.links, self.ids = [], set()

    def handle_starttag(self, tag, attributes):
        attributes = dict(attributes)
        if attributes.get("id"):
            self.ids.add(attributes["id"])
        if tag == "a" and attributes.get("href"):
            self.links.append(attributes["href"])


def check():
    parsed = {}

    def read(page):
        if page not in parsed:
            parsed[page] = Links()
            parsed[page].feed(page.read_text())
        return parsed[page]

    broken = []
    for page in [*OUT.glob("*.html"), *OUT.glob("guide/*.html")]:
        if page.name in ("404.html", "print.html", "toc.html"):
            continue
        for link in read(page).links:
            url = urllib.parse.urlsplit(link)
            if url.scheme or url.netloc:
                continue
            target = (page.parent / urllib.parse.unquote(url.path)).resolve() if url.path else page
            if not target.is_file():
                broken.append(f"{page.relative_to(OUT)}: {link}")
            elif url.fragment and "api" not in target.parts and url.fragment not in read(target).ids:
                broken.append(f"{page.relative_to(OUT)}: {link} (no such heading)")
    if broken:
        fail("broken links:\n" + "\n".join(sorted(set(broken))))
    # Nothing of the machine that built it may end up on the web.
    home = str(pathlib.Path.home()).encode()
    for file in OUT.rglob("*"):
        if file.is_file() and home in file.read_bytes():
            fail(f"{file.relative_to(OUT)} names a folder of this machine")


def publish():
    if not (PAGES_WORKTREE / ".git").exists():
        fail("no worktree at target/site: git worktree add target/site gh-pages")
    for entry in PAGES_WORKTREE.iterdir():
        if entry.name != ".git":
            shutil.rmtree(entry) if entry.is_dir() else entry.unlink()
    shutil.copytree(OUT, PAGES_WORKTREE, dirs_exist_ok=True)


def main():
    arguments = argparse.ArgumentParser(description=__doc__)
    arguments.add_argument("--publish", action="store_true", help="copy into target/site")
    arguments.add_argument("--book-only", action="store_true", help="skip the API reference")
    options = arguments.parse_args()
    if options.publish and options.book_only:
        fail("the site is published with its reference")
    build_book()
    if not options.book_only:
        build_reference()
        check()
    (OUT / ".nojekyll").write_text("")
    (OUT / "README.md").write_text(
        "# The vs-ferris website\n\nGenerated: do not edit here. "
        "The sources are in `site/` on `main`, and `just site-publish` rebuilds this branch.\n"
    )
    if options.publish:
        publish()
    print(f"site: built in {OUT}")


if __name__ == "__main__":
    main()
