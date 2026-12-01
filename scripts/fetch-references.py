#!/usr/bin/env python3
"""Fetch optional pinned checkouts for JVM comparisons. Do not build them."""

import argparse
from pathlib import Path
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parents[1]
REFERENCES = {
    "rascal": (
        "https://github.com/usethesource/rascal",
        "01991b1c25ea380044ce082eac799ac8ab44cccc",
    ),
    "salix-core": (
        "https://github.com/jbdoderlein/salix-core",
        "3a803dfd11ede584201f43a741a9ef56b62da5c2",
    ),
}


def git(path, *args):
    return subprocess.check_output(
        ["git", "-C", str(path), *args], text=True, stderr=subprocess.PIPE
    ).strip()


def check_checkout(path, url, revision):
    """Accept only a clean, detached checkout at the required origin and revision."""
    if path.is_symlink() or not (path / ".git").is_dir():
        raise ValueError(f"Refuse the existing path: {path}. A standalone Git checkout is required.")
    if git(path, "rev-parse", "--show-toplevel") != str(path.resolve()):
        raise ValueError(f"Refuse the existing path: {path}. It is not the checkout root.")
    if git(path, "status", "--porcelain", "--untracked-files=all"):
        raise ValueError(f"Refuse the dirty checkout: {path}. Preserve or remove it manually.")
    if git(path, "rev-parse", "HEAD") != revision:
        raise ValueError(f"Refuse the wrong revision: {path}. Required revision: {revision}.")
    if git(path, "rev-parse", "--abbrev-ref", "HEAD") != "HEAD":
        raise ValueError(f"Refuse the attached checkout: {path}. Detached HEAD is required.")
    if git(path, "remote", "get-url", "origin").removesuffix(".git") != url.removesuffix(".git"):
        raise ValueError(f"Refuse the wrong origin: {path}. Required origin: {url}.")


def fetch_reference(path, url, revision):
    if path.exists() or path.is_symlink():
        check_checkout(path, url, revision)
        print(f"Verified {path} at {revision}.")
        return
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=f".{path.name}-", dir=path.parent) as temporary:
        checkout = Path(temporary) / "checkout"
        subprocess.run(["git", "init", "--quiet", str(checkout)], check=True)
        subprocess.run(["git", "-C", str(checkout), "remote", "add", "origin", url], check=True)
        subprocess.run(
            ["git", "-C", str(checkout), "fetch", "--depth=1", "origin", revision], check=True
        )
        subprocess.run(
            ["git", "-C", str(checkout), "checkout", "--quiet", "--detach", revision], check=True
        )
        check_checkout(checkout, url, revision)
        if path.exists() or path.is_symlink():
            raise ValueError(f"Refuse the path that appeared during fetch: {path}.")
        checkout.rename(path)
    print(f"Fetched {path} at {revision}.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("names", nargs="*", help="Reference names: rascal, salix-core. Default: both.")
    args = parser.parse_args()
    names = list(dict.fromkeys(args.names or REFERENCES))
    for name in names:
        if name not in REFERENCES:
            parser.error(f"Unknown reference: {name}.")
    directory = ROOT / "references"
    try:
        if directory.is_symlink():
            raise ValueError(f"Refuse the symbolic link: {directory}.")
        # Check all existing destinations before fetching any missing checkout.
        for name in names:
            path = directory / name
            if path.exists() or path.is_symlink():
                check_checkout(path, *REFERENCES[name])
        for name in names:
            fetch_reference(directory / name, *REFERENCES[name])
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        print(f"Reference fetch failed: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
