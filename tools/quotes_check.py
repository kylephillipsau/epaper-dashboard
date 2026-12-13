"""Check every quote in quotes.txt against its source, word for word.

    python3 tools/quotes_check.py [quotes.txt] [--cache DIR]

Each quote's author must be listed in tools/quote_sources.toml, its " | Source"
must start with one of that source's `cite` titles, and its text must appear in
the source text. Allowed differences: line breaks and spacing, single, double, curly and straight
quotation marks, dash styles, italics marks, footnote numbers, letter case, and
the quote's final punctuation (a quote may end where the source has a comma).
Anything else fails. Source texts are downloaded once and cached.
Exit status 1 if any quote fails.
"""
import html
import json
import os
import re
import sys
import time
import tomllib
import urllib.parse
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
UA = {"User-Agent": "epaper-dashboard quote check"}


def fetch(url, cache):
    name = re.sub(r"[^A-Za-z0-9.]+", "_", url)[-120:]
    path = os.path.join(cache, name)
    if not os.path.exists(path):
        for wait in (0, 10, 30, 90):
            time.sleep(wait)
            try:
                data = urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=90).read()
                break
            except urllib.error.HTTPError as e:
                if e.code != 429:
                    raise
        else:
            raise SystemExit(f"rate limited: {url}")
        with open(path + ".tmp", "wb") as f:
            f.write(data)
        os.replace(path + ".tmp", path)
        time.sleep(1)
    return open(path, encoding="utf-8", errors="replace").read()


def html_text(h):
    h = re.sub(r'<sup[^>]*class="reference".*?</sup>', "", h, flags=re.S)
    h = re.sub(r'<span class="pagenum.*?</span>', "", h, flags=re.S)
    h = re.sub(r"<(style|script)[^>]*>.*?</\1>", "", h, flags=re.S)
    h = re.sub(r"</p>|<br\s*/?>|</div>|</h\d>", "\n\n", h)
    return html.unescape(re.sub(r"<[^>]+>", "", h))


def wikisource(title, cache):
    url = "https://en.wikisource.org/w/api.php?" + urllib.parse.urlencode(
        {"action": "parse", "page": title, "prop": "text", "format": "json", "formatversion": 2})
    return html_text(json.loads(fetch(url, cache))["parse"]["text"])


def gutenberg_body(t):
    a = re.search(r"\*\*\* ?START OF.*?\*\*\*", t)
    b = re.search(r"\*\*\* ?END OF", t)
    return t[a.end() if a else 0 : b.start() if b else len(t)]


def norm(s):
    s = s.replace("­", "")
    # Any quotation mark matches any other: a quotation inside a quote is
    # written with single curly quotes, whatever the source used.
    s = re.sub(r"[‘’ʼ`“”„\"]", "'", s)
    s = re.sub(r"\s*(?:—|–|--+)\s*", " — ", s)
    s = re.sub(r"\[\d+\]|\{\d+\}", "", s)  # footnote markers
    s = s.replace("_", "")
    s = re.sub(r"\s+", " ", s)
    return s.strip().lower()


def load_sources(cache):
    with open(os.path.join(HERE, "quote_sources.toml"), "rb") as f:
        srcs = tomllib.load(f)["source"]
    for s in srcs:
        if "wikisource" in s:
            texts = [wikisource(s["wikisource"].format(n=n), cache) for n in range(1, s["pages"] + 1)]
        else:
            texts = [fetch(u, cache) for u in s["urls"]]
            texts = [gutenberg_body(t) if "gutenberg.org" in u else html_text(t) if u.endswith((".html", "/")) else t
                     for t, u in zip(texts, s["urls"])]
        s["text"] = norm("\n".join(texts))
    return srcs


def parse(line):
    body, _, source = line.rpartition(" | ") if " | " in line else (line, "", "")
    text, _, author = body.rpartition(" - ")
    text = text.strip()
    if text.startswith(('"', "“")):
        text = text[1:]
    if text.endswith(('"', "”")):
        text = text[:-1]
    return text.strip(), author.strip(), source.strip()


def check(text, author, source, srcs):
    if not author:
        return "no author"
    if not source:
        return "no source"
    mine = [s for s in srcs if author in s["authors"] or "*" in s["authors"]]
    mine = [s for s in mine if any(source.startswith(c) for c in s["cite"])]
    if not mine:
        return f"no source text for {author!r} citing {source!r}"
    q = norm(text).rstrip(".,;:!?")
    for s in mine:
        if q in s["text"]:
            return None
    return "not found in the source text"


def main():
    args = sys.argv[1:]
    cache = os.path.expanduser("~/.cache/epaper-dashboard/sources")
    if "--cache" in args:
        i = args.index("--cache")
        cache = args[i + 1]
        del args[i : i + 2]
    path = args[0] if args else os.path.join(HERE, "..", "quotes.txt")
    os.makedirs(cache, exist_ok=True)
    srcs = load_sources(cache)
    failed = total = 0
    seen = set()
    for n, line in enumerate(open(path, encoding="utf-8"), 1):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        total += 1
        text, author, source = parse(line)
        err = check(text, author, source, srcs)
        if norm(text) in seen:
            err = "duplicate"
        seen.add(norm(text))
        if err:
            failed += 1
            print(f"{path}:{n}: {err}: {text[:70]}")
    print(f"{total - failed} of {total} quotes verified")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
