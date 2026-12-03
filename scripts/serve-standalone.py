#!/usr/bin/env python3
"""Serve the standalone example with the isolation headers required for interruption."""
import argparse
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

class Handler(SimpleHTTPRequestHandler):
    def end_headers(self):
        self.send_header('Cross-Origin-Opener-Policy', 'same-origin')
        self.send_header('Cross-Origin-Embedder-Policy', 'require-corp')
        self.send_header('Access-Control-Allow-Origin', '*')
        self.send_header('Cross-Origin-Resource-Policy', 'cross-origin')
        super().end_headers()

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--port', type=int, default=8002)
    parser.add_argument('--example', choices=['counter', 'plain-ql', 'spacetime-ql', 'spacetime-dsls', 'drambiguity'], default='counter')
    args = parser.parse_args()
    directory = Path(__file__).resolve().parent.parent/('examples/standalone/dist' if args.example == 'counter' else f'examples/{args.example}/dist')
    if not (directory/'index.html').is_file():
        parser.error(f'Build the example first: python3 scripts/build-standalone.py --example {args.example}')
    with ThreadingHTTPServer(('127.0.0.1', args.port), partial(Handler,directory=str(directory))) as server:
        print(f'Standalone Salix at http://127.0.0.1:{server.server_port}', flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass

if __name__ == '__main__':
    main()
