#!/usr/bin/env python3
"""Validate the owned SpaceTime QL snapshot and generate local probe files."""
from pathlib import Path
import argparse
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from prepare_sources import prepare

if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true', help='Check the snapshot without file writes.')
    prepare(Path(__file__).resolve().parent, parser.parse_args().check)
