#!/usr/bin/env python3
"""A fake JustIngredients server for trying the apps without Telegram (development only).

Serves what the core asks for: GET /oauth/authorize (signs in at once), POST /oauth/token
(any code), GET and DELETE /v1/me, GET /v1/recipes (?q= filters by name), GET /v1/recipes/{id} (with an ETag: a 304 when
If-None-Match matches, as the real server). Plain HTTP, so the library must
be built with `dev-http` (build-android.sh --dev-http). No real data, nothing stored.

Android emulator:
    python3 -I scripts/fake-server.py            # listens on 127.0.0.1:8787
    (cd apps/android && ./gradlew installDebug -Pserver=http://10.0.2.2:8787)
then tap « Se connecter » (the tab cannot load the fake page) and, while the tab is open, send
the callback with the `state` of the authorize URL (`adb logcat | grep -o 'state=[^&]*'`):
    adb shell am start -n com.justingredients.app/.MainActivity -a android.intent.action.VIEW \
      -d "'http://10.0.2.2:8787/app/callback?code=x&state=STATE&iss=http%3A%2F%2F10.0.2.2%3A8787'"

iOS simulator (the debug build turns an http:// callback into the `jidev` scheme, which
ASWebAuthenticationSession catches: /oauth/authorize redirects there, no manual step):
    python3 -I scripts/fake-server.py
    ./scripts/build-ios.sh --dev-http
    ./scripts/run-ios-sim.sh http://127.0.0.1:8787
"""

import hashlib
import json
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, quote, urlparse

RECIPES = {
    1: {
        "name": "Tarte aux pommes",
        "memo": "La recette de mamie",
        "english_recipe": False,
        "ingredients": [
            ("farine", 250, "g"),
            ("beurre", 125, "g"),
            ("sucre", 80, "g"),
            ("oeufs", 2, None),
            ("lait", 10, "cl"),
            ("pommes", 4, None),
            ("cannelle", 1, "c. à c."),
            ("sel", None, None),
        ],
        "linked": [(2, "Pâte brisée")],
    },
    2: {
        "name": "Pâte brisée",
        "memo": None,
        "english_recipe": False,
        "ingredients": [("farine", 200, "g"), ("beurre", 100, "g"), ("eau", 5, "cl")],
        "linked": [],
    },
    3: {
        "name": "Pancakes",
        "memo": "Sunday breakfast",
        "english_recipe": True,
        "ingredients": [
            ("flour", 1.5, "cup"),
            ("milk", 1.25, "cup"),
            ("egg", 1, None),
            ("sugar", 1, "tbsp"),
            ("baking powder", 3.5, "tsp"),
        ],
        "linked": [],
    },
}


def card(rid, recipe):
    return {
        "id": rid,
        "name": recipe["name"],
        "memo": recipe["memo"],
        "english_recipe": recipe["english_recipe"],
        "ingredients": [
            {"name": name, "stored": {"quantity": quantity, "unit": unit}}
            for name, quantity, unit in recipe["ingredients"]
        ],
        "linked": [{"id": i, "name": n} for i, n in recipe["linked"]],
    }


class Handler(BaseHTTPRequestHandler):
    def send_json(self, status, body, content_type="application/json", etag=None):
        data = json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        if etag:
            self.send_header("ETag", etag)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def not_found(self):
        self.send_json(404, {"type": "about:blank", "title": "Not Found", "status": 404,
                             "code": "not_found"}, "application/problem+json")

    def do_POST(self):
        length = int(self.headers.get("Content-Length") or 0)
        self.rfile.read(length)
        if urlparse(self.path).path == "/oauth/token":
            self.send_json(200, {"access_token": "fake-access", "refresh_token": "fake-refresh",
                                 "token_type": "Bearer", "expires_in": 3600})
        else:
            self.not_found()

    def do_DELETE(self):
        if urlparse(self.path).path == "/v1/me":
            self.send_response(204)
            self.end_headers()
        else:
            self.not_found()

    def do_GET(self):
        url = urlparse(self.path)
        if url.path == "/oauth/authorize":
            # The iOS debug build waits for jidev://callback (a browser cannot come back to an
            # http:// Universal Link); Android's tab shows this redirect as an error page.
            state = parse_qs(url.query).get("state", [""])[0]
            issuer = quote(f"http://{self.headers.get('Host', '127.0.0.1')}", safe="")
            self.send_response(302)
            self.send_header("Location", f"jidev://callback?code=fake&state={quote(state, safe='')}&iss={issuer}")
            self.send_header("Content-Length", "0")
            self.end_headers()
        elif url.path == "/v1/me":
            self.send_json(200, {"lang": "fr", "unit_view": "french"})
        elif url.path == "/v1/recipes":
            query = parse_qs(url.query).get("q", [""])[0].lower()
            found = [
                {"id": rid, "name": r["name"], "memo": r["memo"]}
                for rid, r in RECIPES.items()
                if query in r["name"].lower()
            ]
            self.send_json(200, {"recipes": found, "next_cursor": None})
        elif url.path.startswith("/v1/recipes/"):
            try:
                rid = int(url.path.rsplit("/", 1)[1])
            except ValueError:
                rid = 0
            if rid in RECIPES:
                body = card(rid, RECIPES[rid])
                etag = '"' + hashlib.sha256(json.dumps(body).encode()).hexdigest()[:16] + '"'
                if self.headers.get("If-None-Match") == etag:
                    self.send_response(304)
                    self.send_header("ETag", etag)
                    self.end_headers()
                else:
                    self.send_json(200, body, etag=etag)
            else:
                self.not_found()
        else:
            self.not_found()


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8787
    print(f"fake server on http://127.0.0.1:{port}", flush=True)
    ThreadingHTTPServer(("127.0.0.1", port), Handler).serve_forever()
