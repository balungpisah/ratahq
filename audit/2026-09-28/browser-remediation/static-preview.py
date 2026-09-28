"""Static document preview only. Never stands in for real-service journey evidence."""
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from pathlib import Path
from urllib.parse import urlsplit
import json
ROOT=Path(__file__).resolve().parents[3]/'engine/ratahq-shell/static'
class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        path=urlsplit(self.path).path
        mapping={'/':'landing.html','/workbench':'index.html','/consumer':'consumer.html','/join':'join.html','/operator':'operator.html'}
        if path=='/consumer/config':
            self.send_response(200);self.send_header('Content-Type','application/json');self.end_headers();self.wfile.write(b'{"token_audience":"https://api.ratahq.test/api/v1/token"}');return
        name=mapping.get(path,path.removeprefix('/static/') if path.startswith('/static/') else '')
        if name=='noble-ed25519.js':
            source=(ROOT/'vendor/noble-ed25519-1.2.6.js').read_text()
            data=('"use strict";window.nobleEd25519=(function(){"use strict";var exports={};'+source+';return exports;})();').encode()
        else:
            target=(ROOT/name).resolve()
            if not name or not target.is_relative_to(ROOT.resolve()) or not target.is_file():self.send_error(404);return
            data=target.read_bytes()
        self.send_response(200);self.send_header('Content-Type','text/html' if name.endswith('.html') else 'text/css' if name.endswith('.css') else 'application/javascript');self.end_headers();self.wfile.write(data)
    def log_message(self,*args):pass
s=ThreadingHTTPServer(('127.0.0.1',0),Handler)
p=Path(__file__).resolve().parent/'evidence/static-preview.json';p.write_text(json.dumps({'url':f'http://127.0.0.1:{s.server_port}','purpose':'static frontend-only probes; no business API'}))
print(f'STATIC_PREVIEW http://127.0.0.1:{s.server_port}',flush=True)
s.serve_forever()
