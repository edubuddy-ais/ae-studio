"""Exercise local integrations in a live backend with a disposable project and vault."""
import base64
from contextlib import closing, contextmanager
import json
import os
from pathlib import Path
import shutil
import socket
import sqlite3
import subprocess
import sys
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.request import Request, urlopen
from urllib.error import HTTPError

ROOT = Path(__file__).resolve().parents[1]
KEY = "freellmapi-operations-fixture"
MODELS = ["fixture-vision"]


@contextmanager
def fixture_gateway():
    calls = []

    class Gateway(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def send_json(self, output):
            data = json.dumps(output).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def do_GET(self):
            assert self.path == "/v1/models"
            assert self.headers.get("Authorization") == "Bearer " + KEY
            self.send_json({"data": [{"id": model} for model in MODELS]})

        def do_POST(self):
            assert self.path == "/v1/chat/completions"
            assert self.headers.get("Authorization") == "Bearer " + KEY
            data = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            calls.append(data)
            self.send_json({"choices": [{"message": {"content": '{"report":"Fixture output"}'}}]})

    with ThreadingHTTPServer(("127.0.0.1", 0), Gateway) as server:
        thread = threading.Thread(target=server.serve_forever)
        thread.start()
        try:
            yield server.server_port, calls
        finally:
            server.shutdown()
            thread.join()


@contextmanager
def live_backend(binary, folder, gateway_port):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    env = dict(os.environ, NEXUS_DATA=str(folder), NEXUS_PORT=str(port), NEXUS_MOCK="0",
               NEXUS_PROJECT=str(folder/"project"), NEXUS_VAULT=str(folder/"vault"),
               NEXUS_KNOWLEDGE=str(folder/"knowledge"), NEXUS_FREELLMAPI_PORT=str(gateway_port),
               NEXUS_DAILY_REQUESTS="10", NEXUS_ENABLE_CLI="0")
    for name in ("GROQ_API_KEY", "FREELLMAPI_API_KEY", "GEMINI_API_KEY"):
        env.pop(name, None)
    if os.name != "nt":
        cli = folder / "codex-fixture"
        cli.write_text(
            "#!/usr/bin/env python3\nimport sys\n"
            "if sys.argv[1:] == ['login', 'status']: raise SystemExit(0)\n"
            "assert '--sandbox' in sys.argv and 'read-only' in sys.argv and sys.argv[-1] == '-'\n"
            "text = sys.stdin.read()\n"
            "assert 'Review progression constraints.' in text and 'Updated stability' in text, text\n"
            "print('CLI fixture received approved specialist and current vault context')\n",
            encoding="utf-8",
        )
        cli.chmod(0o700)
        env["NEXUS_CODEX_EXE"] = str(cli)
    shutil.copytree(ROOT / "knowledge", folder / "knowledge")
    (folder / "vault").mkdir()
    token = subprocess.check_output([binary, "key-create", "operations-fixture"], env=env, text=True).splitlines()[-1]
    server = subprocess.Popen([binary, "serve"], env=env, stdout=subprocess.DEVNULL)

    def request(path, body=None, status=200):
        headers = {"Authorization": "Bearer " + token, "Content-Type": "application/json"}
        payload = None if body is None else json.dumps(body).encode()
        req = Request(f"http://127.0.0.1:{port}{path}", headers=headers, data=payload)
        try:
            with urlopen(req, timeout=5) as resp:
                assert resp.status == status, (path, resp.status)
                return json.load(resp)
        except HTTPError as error:
            assert error.code == status, (path, error.code, error.read())
            return json.load(error)

    try:
        for _ in range(80):
            try:
                assert request("/v1/project")["mock"] is False
                break
            except OSError:
                if server.poll() is not None:
                    raise RuntimeError("Live backend exited")
                time.sleep(.1)
        else:
            raise RuntimeError("Live backend did not start")
        yield request, env
    finally:
        server.terminate()
        server.wait(timeout=10)


def run_blender(env):
    data = Path(env["NEXUS_DATA"])
    helper = [sys.executable, str(ROOT/"tools"/"desktop_tools.py"), "blender"]

    def call(file, action):
        result = subprocess.check_output(helper + [str(file), action], cwd=ROOT, env=env, text=True, timeout=120)
        return Path(json.loads(result)["path"])

    scene = call(ROOT/"templates/model.example.json", "generate")
    inspected = json.loads(call(scene, "inspect").read_text())
    assert any(item["type"] == "MESH" for item in inspected["objects"])
    preview = json.loads(call(scene, "preview").read_text())
    assert 0 < len(preview) <= 3000 and all(len(row["p"]) == 3 for row in preview)
    assert call(scene, "glb").read_bytes().startswith(b"glTF")
    assert call(scene, "fbx").read_bytes().startswith(b"Kaydara FBX Binary")
    assert not any(p.name.endswith(".blend") for p in data.iterdir())
    print(f"Real Blender generate, inspect, preview, GLB and FBX passed ({len(preview)} triangles)")


def main():
    binary = Path(sys.argv[1]).resolve()
    with tempfile.TemporaryDirectory(prefix="ae-operations-") as work, fixture_gateway() as (gateway_port, sent):
        folder = Path(work)
        with live_backend(binary, folder, gateway_port) as (req, env):
            for _ in range(45):
                resource = req("/v1/resources")
                if resource["cpu_percent"] is not None:
                    break
                time.sleep(.1)
            assert 0 <= resource["cpu_percent"] <= 100, resource
            assert 0 < resource["available_ram_bytes"] <= resource["system_ram_bytes"], resource
            assert req("/v1/queue/pause", {"paused": True})["paused"]
            note = {"id": "movement", "markdown": "Verified collision with [[Traversal]]."}
            saved = req("/v1/memory/verified", note)
            original = folder/"vault"/saved["path"]
            assert "collision" in original.read_text(encoding="utf-8")
            assert req("/v1/memory/search", {"query": "collision"})[0]["links"] == ["Traversal"]
            req("/v1/memory/verified", dict(note, markdown="Outdated revision"), status=409)
            req("/v1/memory/verified", dict(note, markdown="Updated stability", expected=saved["revision"]))
            assert len(list(original.parent.parent.glob("Revisions/*.md"))) == 1
            assert req("/v1/memory/search", {"query": "stability"})
            sibling = folder/"vault"/"Ae Studio"/"other-workspace"/"Handoffs"
            sibling.mkdir(parents=True)
            (sibling/"fixture.md").write_text("hiddenforothervault", encoding="utf-8")
            assert not req("/v1/memory/search", {"query": "hiddenforothervault"})

            profile = {"id": "custom-quest", "name": "Quest specialist", "lead": "codex",
                       "instructions": "Review progression constraints.", "skills": ["roblox-engineering"]}
            req("/v1/agents/profiles", profile)
            assert any(p["id"] == profile["id"] for p in req("/v1/agents"))
            task = {"agent": profile["id"], "prompt": "Review a quest"}
            first = req("/v1/tasks", task, status=202)
            assert req("/v1/tasks", task, status=202)["id"] == first["id"]
            req("/v1/agents/profiles/custom-quest/remove", {}, status=409)
            req(f"/v1/tasks/{first['id']}/cancel", {})
            assert req("/v1/agents/profiles/custom-quest/remove", {})["state"] == "removed"

            if os.name != "nt":
                assert req("/v1/providers/codex/enable-cli", {})["enabled"]
                req("/v1/agents/profiles", profile)
                queued = req("/v1/tasks", dict(task, prompt="Review quest stability"), status=202)
                assert req("/v1/queue/pause", {"paused": False})["paused"] is False
                for _ in range(60):
                    finished = req(f"/v1/tasks/{queued['id']}")
                    if finished["status"] not in ("queued", "running"):
                        break
                    time.sleep(.1)
                assert finished["status"] == "completed", finished
                assert "CLI fixture received" in finished["result"]
                req("/v1/queue/pause", {"paused": True})

            checked = req("/v1/providers/check", {"key": KEY, "authorize_configuration": True})
            req("/v1/providers/activate", {"provider": "freellmapi", "model": MODELS[0],
                                         "confirm_free": True, "discovery": checked["discovery"]})
            selected = req("/v1/tools/begin", {"tool": "blender"})
            req("/v1/tools/begin", {"tool": "mcp-list"}, status=409)
            req("/v1/queue/pause", {"paused": False}, status=409)
            play = {"agent": "pc-8-10", "scenario": "Check movement and stability", "device": "pc"}
            req("/v1/playtests/begin", play, status=409)
            if "--blender" in sys.argv:
                run_blender(env)
            req("/v1/tools/end", {"lease": "invalid"}, status=409)
            assert req("/v1/tools/end", selected)["released"]

            started = req("/v1/playtests/begin", play)
            play_route = f"/v1/playtests/{started['id']}"
            assert "Updated stability" in started["context"]
            req("/v1/tools/begin", {"tool": "blender"}, status=409)
            captured = base64.b64encode(b"\x89PNG\r\n\x1a\n" + b"x" * 70_000).decode()
            payload = {"instruction": "Return a fixture report.", "context": "fixture screenshot",
                       "screenshot": "https://example.invalid/image.png"}
            req(play_route + "/vision", payload, status=400)
            result = req(play_route + "/vision", dict(payload, screenshot="data:image/png;base64," + captured))
            assert json.loads(result["output"])["report"] == "Fixture output"
            assert len(sent) == 1 and sent[0]["model"] == MODELS[0]
            assert req(play_route + "/finish", {"report": "Fixture review.", "success": True})["status"] == "awaiting_approval"
            req(play_route + "/vision", dict(payload, screenshot="data:image/png;base64," + captured), status=400)
            assert len(sent) == 1
            with closing(sqlite3.connect(folder/"nexus.sqlite")) as db:
                secrets = db.execute("SELECT secret FROM provider_connections").fetchall()
                assert len(secrets) == (1 if os.name == "nt" else 0)
                assert all(KEY.encode() not in row[0] for row in secrets)
    print("Live local workflow, vault, profiles, external tool exclusion and vision fixture passed")


if __name__ == "__main__":
    main()
