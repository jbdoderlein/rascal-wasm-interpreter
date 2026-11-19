#!/usr/bin/env python3
"""Compare selected Content replies without ordering Rascal maps and sets."""
from html.parser import HTMLParser
from pathlib import Path
import json

HERE = Path(__file__).resolve().parent


class Markup(HTMLParser):
    def __init__(self, source):
        super().__init__(convert_charrefs=False)
        self.events = []
        self.feed(source)
        self.close()

    def handle_starttag(self, tag, attrs):
        normalized = []
        for name, value in attrs:
            if name == 'style':
                # These replies contain unique simple declarations from a Rascal map.
                declarations = [part.strip() for part in value.split(';') if part.strip()]
                keys = [part.split(':', 1)[0].strip() for part in declarations]
                assert len(keys) == len(set(keys)), 'Repeated CSS properties require ordered comparison.'
                value = tuple(sorted(declarations))
            normalized.append((name, value))
        assert len(attrs) == len({name for name, _ in attrs}), 'Duplicate attributes require separate handling.'
        self.events.append(('start', tag, sorted(normalized)))

    def handle_endtag(self, tag):
        self.events.append(('end', tag))

    def handle_data(self, data):
        self.events.append(('text', data))

    def handle_entityref(self, name):
        self.events.append(('entity', name))

    def handle_charref(self, name):
        self.events.append(('char', name))

    def handle_comment(self, value):
        self.events.append(('comment', value))


def patch(value):
    if isinstance(value, list):
        return [patch(item) for item in value]
    if not isinstance(value, dict):
        return value
    value = {key: patch(item) for key, item in value.items()}
    edits = value.get('edits')
    if edits and all(edit.get('type') == 'setExtra' for edit in edits):
        assert len(edits) == len({edit['name'] for edit in edits})
        # Diff emits distinct map entries. Cyto applies all entries before rendering.
        value['edits'] = sorted(edits, key=lambda edit: edit['name'])
    if value.get('type') == 'setExtra' and value['name'] in {
        'graph', 'nodes', 'nodeclasses', 'positions', 'labels', 'boxes', 'parents',
    }:
        # Cyto.rsc converts these sets and relations to JSON arrays.
        value['extra'] = sorted(value['extra'], key=lambda item: json.dumps(item, sort_keys=True))
    return value


def compare(result):
    requests = result['requests']
    assert [row['path'] for row in requests] == ['/', '/QL/init']
    for row in requests:
        response = row['result']
        assert response['diagnostic'] is None, response
        assert response['output'] == ''
        assert response['response']['status'] == 'ok'
    boot = requests[0]['result']['response']
    initial = requests[1]['result']['response']
    assert boot['mimeType'] == 'text/html'
    assert initial['mimeType'] == 'application/json'
    assert Markup(boot['body']).events == Markup((HERE/'boot-html.html').read_text()).events, 'Boot HTML differs.'
    assert patch(json.loads(initial['body'])) == patch(json.loads((HERE/'init-json.json').read_text())), 'Initialization patch differs.'


if __name__ == '__main__':
    import sys
    for file in sys.argv[1:]:
        compare(json.loads(Path(file).read_text()))
        print(f'Content matches the JVM: {file}')
