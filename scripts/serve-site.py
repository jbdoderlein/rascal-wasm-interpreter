#!/usr/bin/env python3
"""Serve the Pages build locally. The service worker supplies browser isolation."""
import argparse
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path


class Handler(SimpleHTTPRequestHandler):
    def end_headers(self):
        self.send_header('Access-Control-Allow-Origin', '*')
        super().end_headers()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--port', type=int, default=8000)
    args = parser.parse_args()
    directory = Path(__file__).resolve().parents[1] / 'dist/site'
    if not (directory / 'index.html').is_file():
        parser.error('Build the site first: python3 scripts/build-site.py')
    with ThreadingHTTPServer(('127.0.0.1', args.port), partial(Handler, directory=str(directory))) as server:
        print(f'Runtime site at http://127.0.0.1:{server.server_port}', flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass


if __name__ == '__main__':
    main()
