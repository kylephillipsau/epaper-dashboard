#!/usr/bin/env python3
"""Collect candidate artworks for the dashboard from the Cleveland Museum of Art's
open-access API (CC0 only, with an image). Run on a workstation, not the Pi:

    python3 -I tools/art_candidates.py > candidates.json

The candidates are then pruned by hand (tools/contact_sheet.py helps) and the keepers
written to art.toml, which is what the dashboard reads. Nothing here runs on the Pi.
"""
import json
import sys
import time
import urllib.parse
import urllib.request

API = "https://openaccess-api.clevelandart.org/api/artworks/"

# Printmakers and draughtsmen whose work reads well in 16 greys. Kept to landscape,
# architecture, nature and everyday scenes; the hand pruning catches the rest.
QUERIES = [
    ("Albrecht Dürer", "Print"), ("Rembrandt", "Print"), ("Hokusai", "Print"),
    ("Hiroshige", "Print"), ("Piranesi", "Print"), ("Whistler", "Print"),
    ("Wenceslaus Hollar", "Print"), ("Jacques Callot", "Print"), ("Canaletto", "Print"),
    ("Claude Lorrain", "Print"), ("Charles Meryon", "Print"), ("Francis Seymour Haden", "Print"),
    ("Jean-François Millet", "Print"), ("Charles-François Daubigny", "Print"),
    ("Martin Schongauer", "Print"), ("Lucas van Leyden", "Print"), ("Hercules Segers", "Print"),
    ("Thomas Bewick", "Print"), ("J. M. W. Turner", "Print"), ("Jacob van Ruisdael", "Print"),
    ("Adriaen van Ostade", "Print"), ("Félix Bracquemond", "Print"),
    (None, "Drawing"),  # the collection's highlighted drawings
]
PER_QUERY = 40


def fetch(params):
    url = API + "?" + urllib.parse.urlencode(params)
    req = urllib.request.Request(url, headers={"User-Agent": "epaper-dashboard art list"})
    with urllib.request.urlopen(req, timeout=60) as r:
        return json.load(r)["data"]


def main():
    seen, out = set(), []
    for artist, kind in QUERIES:
        params = {"cc0": 1, "has_image": 1, "type": kind, "limit": PER_QUERY}
        if artist:
            params["q"] = artist
        else:
            params["highlight"] = 1
        for d in fetch(params):
            web = (d.get("images") or {}).get("web") or {}
            creators = d.get("creators") or []
            who = creators[0]["description"] if creators else ""
            if artist and artist.split()[-1].lower() not in who.lower():
                continue  # the search also matches "after X", "school of X", mentions
            if d["id"] in seen or not web.get("url"):
                continue
            seen.add(d["id"])
            out.append({
                "id": d["id"],
                "title": d["title"],
                "artist": who.split(" (")[0],
                "date": d.get("creation_date") or "",
                "technique": d.get("technique") or "",
                "url": web["url"],
                "width": int(web.get("width") or 0),
                "height": int(web.get("height") or 0),
                "bytes": int(web.get("filesize") or 0),
            })
        time.sleep(0.5)
    json.dump(out, sys.stdout, indent=1, ensure_ascii=False)
    print(f"{len(out)} candidates", file=sys.stderr)


if __name__ == "__main__":
    main()
