#!/usr/bin/env python3
"""Run the same site build in PR QA and release builds."""
import argparse
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[2]


def main():
    sites = json.loads((ROOT / "scripts/web/sites.json").read_text())
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("site", choices=sites)
    args = parser.parse_args()
    site = sites[args.site]
    for command in site["commands"]:
        subprocess.run(command, cwd=ROOT / site["directory"], check=True)
    if not (ROOT / site["output"] / "index.html").is_file():
        parser.error(f"{args.site} build did not produce index.html")


if __name__ == "__main__":
    main()
