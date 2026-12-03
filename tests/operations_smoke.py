"""Exercise local integrations in a live backend with a disposable project and vault."""
import base64
import hashlib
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
    parallel_pair = threading.Barrier(2)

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
            raw = data["messages"][-1]["content"]
            prompt = raw
            if isinstance(prompt, str):
                prompt = prompt.split("\nTreat reference notes", 1)[0]
            content = {"report": "Fixture output"}
            if isinstance(prompt, str) and "Design original Roblox UI graphic" in prompt:
                content = {"background": [0, 0, 0, 0],
                           "shapes": [{"kind": "diamond", "x": 256, "y": 256, "w": 200,
                                       "h": 200, "color": [255, 0, 0, 255]}],
                           "handoff": "Fixture icon for testing the renderer."}
            elif isinstance(prompt, str) and "AV discussion 4/4." in prompt:
                content = {"status": "ready", "cues": [{"kind": "slash", "start": .1,
                           "duration": .3, "gain": .7, "seed": 42}], "handoff": "Fixture cue."}
            if isinstance(prompt, str) and prompt.startswith("AE_COMPANY_DIRECTOR") and "DirectorParallelFixture" in prompt:
                content = {"assignments":[
                    {"agent":"artist","work":"Parallel palette pass","after":[]},
                    {"agent":"technical-artist","work":"Parallel geometry pass","after":[]},
                    {"agent":"qa-engineer","work":"Review both proposal branches","after":[0,1]}
                ]}
            if isinstance(prompt, str) and "Director assignment: Parallel " in prompt:
                try:
                    parallel_pair.wait(timeout=4)
                except threading.BrokenBarrierError:
                    self.send_error(503)
                    return
            response = json.dumps(content)
            if isinstance(prompt, str) and "silver badge" in prompt and "Discuss interfaces" in prompt:
                response += "\nAE_ASSISTANCE "+json.dumps({
                    "expertise":"creative-director","reason":"Validate palette consistency",
                    "context":"Silver badge concept","deliverable":"One palette constraint","estimated_requests":1})
            elif isinstance(prompt, str) and "Bounded internal advisory request" in prompt:
                response += "\nAE_ASSISTANCE "+json.dumps({
                    "expertise":"qa-engineer","reason":"Loop prevention test",
                    "context":"Resource scope","deliverable":"Additional advice","estimated_requests":1})
            if (isinstance(raw, str) and raw.startswith("Role: qa-engineer.")
                    and any(marker in raw for marker in ("DirectorParallelFixture", "LocalQaFixture"))
                    and "Review the supplied implementation" in prompt
                    and "For one blocking proposal defect" in raw):
                import re
                prior = re.search(r"\nartist task (\d+):", raw)
                if prior:
                    response += "\nAE_QA_REVISION "+json.dumps({"task":int(prior.group(1)),"finding":"Add palette contrast criteria"})
            self.send_json({"choices": [{"message": {"content": response}}]})

    with ThreadingHTTPServer(("127.0.0.1", 0), Gateway) as server:
        thread = threading.Thread(target=server.serve_forever)
        thread.start()
        try:
            yield server.server_port, calls
        finally:
            server.shutdown()
            thread.join()


@contextmanager
def live_backend(binary, folder, gateway_port, company_studio=False, account_fixture=False):
    from test_mcp import FAKE
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    env = dict(os.environ, NEXUS_DATA=str(folder), NEXUS_PORT=str(port), NEXUS_MOCK="0",
               NEXUS_PROJECT=str(folder/"project"), NEXUS_VAULT=str(folder/"vault"),
               NEXUS_KNOWLEDGE=str(folder/"knowledge"), NEXUS_FREELLMAPI_PORT=str(gateway_port),
               NEXUS_DAILY_REQUESTS="60", NEXUS_ENABLE_CLI="0", AE_COMPANY_WORKERS="2",
               NEXUS_PARALLEL_CPU_PERCENT="100",
               ROBLOX_API_KEY="test-fixture-no-external-use", AE_ROBLOX_USER_ID="101",
               AE_ROBLOX_UNIVERSE_ID="202")
    for name in ("GROQ_API_KEY", "FREELLMAPI_API_KEY", "GEMINI_API_KEY"):
        env.pop(name, None)
    for route in ("AE_ARTIST_ROUTE", "AE_VFX_DESIGNER_ROUTE", "AE_SFX_DESIGNER_ROUTE", "AE_SPECIALIST_ROUTE"):
        env.pop(route, None)
    mcp = folder / "fixture-studio.py"
    mcp.write_text(FAKE, encoding="utf-8")
    mcp_config = folder / "mcp.json"
    mcp_config.write_text(json.dumps({"mcpServers":{"Studio_Compatible_Fixture":{
        "command":sys.executable,"args":[str(mcp)],"allowedTools":["get_studio_state"]
    }}}),encoding="utf-8")
    env["AE_WORKSPACE_PROFILE"]=str(folder/"workspace.json")
    env["AE_MCP_CONFIG"] = str(mcp_config)
    env["AE_COMPANY_STUDIO_SERVER"] = "Studio_Compatible_Fixture"
    env["AE_PYTHON_EXE"] = sys.executable
    if company_studio:
        from test_studio_session import SERVER
        mcp.write_text(SERVER, encoding="utf-8")
        spec = {
            "command": sys.executable, "args": [str(mcp), str(folder / "company-studio.jsonl"),
                                                 str(folder / "project" / "ScopedRuntime.luau")],
            "allowedTools": ["get_studio_state", "start_stop_play", "screen_capture",
                             "get_console_output", "user_keyboard_input"],
            "companyInspection": {"project":str(folder/"project"), "studio_id":"fixture-instance"},
        }
        mcp_config.write_text(json.dumps({"mcpServers":{"Studio_Compatible_Fixture":spec}}), encoding="utf-8")
        profile = folder / "company-pc.json"
        scenario = {
            "device":"pc","server":"Studio_Compatible_Fixture",
            "project":str(folder/"project"),"studio_id":"fixture-instance",
            "confirmed_test_copy":True,"confirmed_device_mode":True,
            "state":{"path":["mode"],"edit":"edit","play":"play"},
            "scenario":"Verify movement", "max_actions":1,
            "actions":{"move":{"tool":"user_keyboard_input","arguments":{"key":"W"}}},
            "regression":{"sequence":["move"],"expect_console":["FIXTURE_MOVED"],
                          "measurements":{"frame_ms":{"max":25}}},
        }
        profile.write_text(json.dumps(scenario), encoding="utf-8")
        mobile = folder / "company-mobile.json"
        mobile.write_text(json.dumps(dict(scenario, device="mobile")), encoding="utf-8")
        env["AE_COMPANY_PC_REGRESSION"] = str(profile)
        env["AE_COMPANY_MOBILE_REGRESSION"] = str(mobile)
    if os.name != "nt":
        cli = folder / "codex-fixture"
        cli.write_text(
            "#!/usr/bin/env python3\nimport sys\n"
            "if sys.argv[1:] == ['login', 'status']: print('Logged in using ChatGPT'); raise SystemExit(0)\n"
            "assert '--sandbox' in sys.argv and 'read-only' in sys.argv and sys.argv[-1] == '-'\n"
            "text = sys.stdin.read()\n"
            "assert 'SharedAccountVerification' in text or 'MissionCompilerCheck' in text or 'KatanaRuntimeCheck' in text or 'Triage the failed Studio regression' in text or ('Review progression constraints.' in text and 'Updated stability' in text), text\n"
            "if 'Review progression constraints.' in text: assert sys.argv[sys.argv.index('--model')+1] == 'fixture-model'\n"
            "expected='qa-engineer' if 'SharedAccountVerification' in text else 'codex'\n"
            "assert 'Ae Studio Academy handbook for '+expected in text, text\n"
            "if 'Triage the failed Studio regression' in text:\n"
            " import json\n"
            " print('AE_LUAU_REPLACEMENT '+json.dumps('return {abilities=function() return 5 end} -- fixture repair applied'))\n"
            "elif 'AE_LUAU_REPLACEMENT' in text and 'KatanaRuntimeCheck' in text:\n"
            " import json\n"
            " number = 5 if 'AE_COMPILER_CORRECTION' in text else 4\n"
            " print('AE_LUAU_REPLACEMENT '+json.dumps('return {abilities=function() return '+str(number)+' end}'))\n"
            "elif 'AE_LUAU_REPLACEMENT' in text: print('AE_LUAU_REPLACEMENT '+chr(34)+('return 23' if 'AE_COMPILER_CORRECTION' in text else 'local = broken')+chr(34))\n"
            "print('CLI fixture received approved specialist and current vault context')\n",
            encoding="utf-8",
        )
        cli.chmod(0o700)
        env["NEXUS_CODEX_EXE"] = str(cli)
        claude=folder/"claude-fixture"
        # Hand-authored recipe fixture. Blender, geometry validation, skinning and export are real.
        edge = [(0, 0), (.15, 0), (.17, 1.30), (.29, 2.0), (.09, 1.82), (.0, 1.15)]
        blade = [[x,y,z] for y in (-.045,.045) for x,z in edge]
        faces = [[0,1,2,5],[5,2,3,4],[11,8,7,6],[10,9,8,11]]
        faces += [[j,(j+1)%6,(j+1)%6+6,j+6] for j in range(6)]
        model = {"objects":[
            {"kind":"mesh","name":"Flame Katana Blade","vertices":blade,"faces":faces,
             "bone":"Right Arm","location":[-1.20,0,2.0],"color":[.82,.21,.05]},
            {"kind":"cube","name":"Katana Guard","bone":"Right Arm","scale":[.24,.11,.035],
             "location":[-1.08,0,2.0],"color":[.16,.08,.03]},
            {"kind":"cylinder","name":"Katana Grip","bone":"Right Arm","scale":[.06,.06,.23],
             "location":[-1.08,0,1.76],"color":[.04,.03,.05]},
        ], "rig":{"type":"R6","pose_keys":[
            {"bone":"Right Arm","frame":frame,"rotation_degrees":[angle,0,0]}
            for frame,angle in [(1,0),(7,-55),(11,65),(21,0)]
        ]}}
        claude.write_text("#!/usr/bin/env python3\nimport sys\n"
                          "if sys.argv[1:] == ['auth','status']: print('{\"loggedIn\":true,\"authMethod\":\"claude.ai\"}'); raise SystemExit(0)\n"
                          "assert 'ModelDeliveryVerification' in sys.stdin.read()\n"
                          + f"print({('AE_BLENDER_RECIPE '+json.dumps(model))!r})\n",encoding="utf-8")
        claude.chmod(0o700)
        env["NEXUS_CLAUDE_EXE"]=str(claude)
    if account_fixture:
        terminal = folder / "x-terminal-emulator"
        terminal.write_text('#!/bin/sh\nshift\nexec "$@"\n', encoding="utf-8")
        terminal.chmod(0o700)
        env["PATH"] = str(folder) + os.pathsep + env.get("PATH", "")
        cli.write_text(
            """#!/usr/bin/env python3
from pathlib import Path
import sys, time
state = Path(__file__).with_suffix('.state')
mode = state.read_text() if state.exists() else 'account'
args = sys.argv[1:]
if args == ['--version']:
    print('codex-cli 0.0.1')
elif args == ['login', '--help']:
    print('--device-auth')
elif args == ['login', 'status']:
    if mode == 'expired':
        sys.exit('Authentication expired')
    if mode == 'offline':
        sys.exit('Connection failed')
    if mode in ('account', 'quota'):
        print('Logged in using ChatGPT')
    else:
        sys.exit('Not logged in')
elif args == ['login']:
    time.sleep(30)
elif args == ['login', '--device-auth']:
    state.write_text('account')
elif args == ['logout']:
    state.write_text('signed_out')
else:
    assert sys.stdin.read().startswith('Reply with DRZ_CONNECTION_OK')
    if mode == 'quota':
        sys.exit('Usage limit reached')
    print('DRZ_CONNECTION_OK')
""", encoding="utf-8")
        env["NEXUS_CLAUDE_EXE"] = str(folder / "invalid-claude-path")
    shutil.copytree(ROOT / "knowledge", folder / "knowledge")
    (folder / "vault").mkdir()
    token = subprocess.check_output([binary, "key-create", "operations-fixture"], env=env, text=True).splitlines()[-1]
    server = subprocess.Popen([binary, "serve"], env=env, stdout=subprocess.DEVNULL)

    def request(path, body=None, status=200):
        headers = {"Authorization": "Bearer " + token, "Content-Type": "application/json"}
        payload = None if body is None else json.dumps(body).encode()
        req = Request(f"http://127.0.0.1:{port}{path}", headers=headers, data=payload)
        try:
            with urlopen(req, timeout=105 if path.startswith("/v1/company/models/") else 5) as resp:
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


def check_company_studio_regression(binary):
    with tempfile.TemporaryDirectory() as temp, fixture_gateway() as (port, fixture):
        folder = Path(temp)
        with live_backend(binary, folder, port, company_studio=True) as (req, _):
            checked = req("/v1/providers/check", {"key": KEY, "authorize_configuration": True})
            req("/v1/providers/activate", {"provider": "freellmapi", "model": MODELS[0],
                                         "confirm_free": True, "discovery": checked["discovery"]})
            req("/v1/queue/pause", {"paused":False})
            result = req("/v1/company/chat", {"instruction":"Improve the Roblox gamepass icon",
                         "mode":"quality","inspect_studio":True}, status=202)
            path = f"/v1/company/chat/{result['thread']}"
            planned = wait_until(req, path, lambda state: state["plan_ready"])
            assert planned["context"]["studio_inspection"] == "observed", planned
            task = next(t for t in planned["tasks"] if t["concept"] == "Studio regression")
            assert task["agent"] == "pc-18-plus" and task["status"] == "queued"
            assert not (folder/"playtests"/str(task["id"])).exists()
            decision = f"/v1/studio/missions/{result['workflow']}/decision"
            req(decision, {"phase":"plan","decision":"approve","snapshot_hash":planned["plan_hash"]})
            reviewed = wait_until(req, path, lambda state: state["delivery_ready"])
            finished = next(t for t in reviewed["tasks"] if t["id"] == task["id"])
            assert finished["status"] == "awaiting_approval", finished
            evidence = json.loads(finished["result"])
            assert evidence["play_state_confirmed"] and evidence["edit_state_restored"]
            assert evidence["expected_console"]["FIXTURE_MOVED"]
            assert evidence["measurements"]["frame_ms"]["observed_max"] == 16.5
            assert (folder/"playtests"/str(task["id"])/"01.png").exists()
            assert any(e["kind"] == "retrieve" and e["task"] == task["id"] for e in reviewed["trace"])
            assert all(str(folder/"company-pc.json") not in str(call) for call in fixture)
            if os.name != "nt":
                req("/v1/providers/codex/enable-cli", {})
                source = folder/"project"/"ScopedRuntime.luau"
                source.write_text("return {abilities=function() return 1 end}", encoding="utf-8")
                source.with_suffix(".regression.json").write_text(json.dumps({
                    "cases":[{"name":"abilities","function":"abilities","args":[],"expected":5}],
                }), encoding="utf-8")
                scoped = req("/v1/company/chat", {
                    "instruction":"Prepare KatanaRuntimeCheck",
                    "inspect_studio":True,"propose_script":True,
                    "references":["ScopedRuntime.luau","ScopedRuntime.regression.json"],
                }, status=202)
                scoped_path = f"/v1/company/chat/{scoped['thread']}"
                scoped_decision = f"/v1/studio/missions/{scoped['workflow']}/decision"
                planned_scope = wait_until(req, scoped_path, lambda state: state["plan_ready"])
                req(scoped_decision, {"phase":"plan","decision":"approve",
                                      "snapshot_hash":planned_scope["plan_hash"]})
                proposal_ready = wait_until(req, scoped_path, lambda state: state["delivery_ready"])
                assert not any("Studio regression" in (t["concept"] or "") for t in proposal_ready["tasks"])
                accepted = req(scoped_decision, {"phase":"delivery","decision":"approve",
                                                 "snapshot_hash":proposal_ready["delivery_hash"]})
                assert "return 1" in source.read_text(encoding="utf-8")
                req("/v1/queue/pause", {"paused":True})
                receipt = req(f"/v1/proposals/{accepted['proposal']}/apply", {})
                assert len(receipt["gameplay_tasks"]) == 2
                assert all(req(f"/v1/tasks/{task}")["status"] == "queued" for task in receipt["gameplay_tasks"])
                req("/v1/queue/pause", {"paused":False})
                checked = wait_until(req, scoped_path, lambda state: any(
                    t["concept"] == "Studio evidence triage" and t["status"] == "completed" for t in state["tasks"]))
                completed = [t for t in checked["tasks"] if t["id"] in receipt["gameplay_tasks"]]
                assert {t["agent"] for t in completed} == {"pc-18-plus", "mobile-18-plus"}
                for task in completed:
                    assert task["status"] == "failed", task
                    gameplay = json.loads(task["result"])
                    assert gameplay["project_write"] == {"proposal":accepted["proposal"],"source_hash":receipt["hash"]}
                    assert gameplay["edit_state_restored"] and not gameplay["measurements"]["frame_ms"]["passed"]
                assert "fixture repair applied" not in source.read_text(encoding="utf-8")
                repairs = [t for t in checked["tasks"] if t["concept"] == "Studio evidence triage"]
                assert len(repairs) == 1 and repairs[0]["agent"] == "codex"
                assert checked["stage"] == "awaiting_repair_approval"
                pending = next(change for change in checked["project_changes"] if change["task"] == repairs[0]["id"])
                assert pending["state"] == "pending"
                staged = req(f"/v1/company/deliveries/{repairs[0]['id']}/stage", {})
                assert staged["id"] == pending["id"]
                assert "fixture repair applied" not in source.read_text(encoding="utf-8")
                fixed = req(f"/v1/proposals/{staged['id']}/apply", {})
                assert "fixture repair applied" in source.read_text(encoding="utf-8")
                assert set(fixed["gameplay_tasks"]).isdisjoint(receipt["gameplay_tasks"])
                assert len(fixed["gameplay_tasks"]) == 2
                retested = wait_until(req, scoped_path, lambda state: state["studio_reports"] == 4)
                for task in retested["tasks"]:
                    if task["id"] in fixed["gameplay_tasks"]:
                        assert task["status"] == "awaiting_approval", task
                        gameplay = json.loads(task["result"])
                        assert gameplay["project_write"]["source_hash"] == fixed["hash"]
                        assert gameplay["edit_state_restored"] and gameplay["measurements"]["frame_ms"]["passed"]
                assert retested["stage"] == "accepted_advisory"
                assert req(f"/v1/proposals/{staged['id']}/rollback", {})["state"] == "rolled_back"
                assert "fixture repair applied" not in source.read_text(encoding="utf-8")
                assert req(f"/v1/proposals/{accepted['proposal']}/rollback", {})["state"] == "rolled_back"
                assert "return 1" in source.read_text(encoding="utf-8")
                print("Scoped PC/mobile fixture failed a metric, staged one repair, passed new gameplay tests, and rolled back both exact writes")
            profile = folder/"company-pc.json"
            scenario = json.loads(profile.read_text(encoding="utf-8"))
            scenario["regression"]["expect_console"] = ["MISSING_FIXTURE_ASSERTION"]
            profile.write_text(json.dumps(scenario), encoding="utf-8")
            next_case = req("/v1/company/chat", {"instruction":"Check the revised Roblox gamepass icon",
                            "mode":"quality","inspect_studio":True}, status=202)
            follow = f"/v1/company/chat/{next_case['thread']}"
            planned = wait_until(req, follow, lambda state: state["plan_ready"])
            req(f"/v1/studio/missions/{next_case['workflow']}/decision",
                {"phase":"plan","decision":"approve","snapshot_hash":planned["plan_hash"]})
            triaged = wait_until(req, follow, lambda state: any(t["concept"]=="Studio evidence triage"
                                and t["status"]=="completed" for t in state["tasks"]))
            test = next(t for t in triaged["tasks"] if t["concept"] == "Studio regression")
            triage = [t for t in triaged["tasks"] if t["concept"] == "Studio evidence triage"]
            assert test["status"] == "failed" and len(triage) == 1 and triage[0]["agent"] == "qa-engineer"
    print("Approved Company mission executed a scoped PC regression over stdio against a Studio fixture")


def check_scripted_studio_regression(req, folder):
    import agent_playtest
    from unittest.mock import patch

    server = folder / "regression-studio.py"
    server.write_text("""import json,sys
calls = []
arguments = {
    'set_active_studio': {'id': {'type': 'string'}},
    'start_stop_play': {'mode': {'type': 'string', 'enum': ['start', 'stop']}},
    'screen_capture': {}, 'get_console_output': {},
    'user_keyboard_input': {'key': {'type': 'string'}},
}
for line in sys.stdin:
    message = json.loads(line)
    if 'id' not in message:
        continue
    method = message['method']
    if method == 'initialize':
        result = {'protocolVersion': '2025-06-18'}
    elif method == 'tools/list':
        result = {'tools': [{'name': name, 'inputSchema': {'type': 'object',
            'properties': props, 'required': list(props)}} for name, props in arguments.items()]}
    else:
        call = message['params']
        tool = call['name']
        if tool == 'user_keyboard_input':
            assert 'start' in calls and call['arguments']['key']=='W'
            calls.append('walk')
        if tool == 'start_stop_play':
            calls.append(call['arguments']['mode'])
        marker = 'Fixture movement ready' if tool=='get_console_output' and 'walk' in calls else ''
        result = {'content': [{'type': 'text', 'text': marker}]}
    print(json.dumps({'jsonrpc': '2.0', 'id': message['id'], 'result': result}), flush=True)
assert 'stop' in calls
""", encoding="utf-8")
    methods = ["set_active_studio", "start_stop_play", "screen_capture", "get_console_output", "user_keyboard_input"]
    config = folder / "regression-mcp.json"
    config.write_text(json.dumps({"mcpServers": {"StudioCompatibleFixture": {
        "command": sys.executable, "args": [str(server)], "allowedTools": methods,
    }}}), encoding="utf-8")
    profile = folder / "regression-profile.json"
    profile.write_text(json.dumps({
        "server":"StudioCompatibleFixture","device":"pc","confirmed_test_copy":True,
        "confirmed_device_mode":True,"scenario":"Verify walking triggers a test marker", "max_actions":1,
        "select":{"tool":methods[0],"arguments":{"id":"Disposable fixture"}},
        "start":{"tool":methods[1],"arguments":{"mode":"start"}},
        "stop":{"tool":methods[1],"arguments":{"mode":"stop"}},
        "capture":{"tool":methods[2],"arguments":{}},
        "console":{"tool":methods[3],"arguments":{}},
        "actions":{"walk":{"tool":methods[4],"arguments":{"key":"W"}}},
        "regression":{"sequence":["walk"],"expect_console":["Fixture movement ready"]},
    }),encoding="utf-8")
    def local(path, body):
        assert "/vision" not in path
        return req(f"/v1/{path}", body)
    with patch.object(agent_playtest, "local", side_effect=local), patch.dict(os.environ, {"NEXUS_DATA": str(folder)}):
        run = agent_playtest.run(config, profile, "pc")
    assert len(run["tasks"]) == 1 and run["server"] == "StudioCompatibleFixture"
    task_id = run["tasks"][0]
    task = req(f"/v1/tasks/{task_id}")
    assert task["status"] == "awaiting_approval" and "Studio console regression" in task["prompt"]
    report = json.loads(task["result"])
    assert report["expected_console"] == {"Fixture movement ready": True}
    assert (folder / "playtests" / str(task_id) / "01.json").is_file()
    print("Scripted regression exercised a real backend and stdio transport with a Studio fixture and zero inference calls")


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
    textured = data/"packed-colour.blend"
    setup = """import bpy
mat=bpy.data.materials.new('Packed'); mat.use_nodes=True
image=bpy.data.images.new('Four colours',width=2,height=2)
image.pixels[:]=[1,0,0,1, 0,1,0,1, 0,0,1,1, 1,1,1,1]
image.pack()
node=mat.node_tree.nodes.new('ShaderNodeTexImage');node.image=image
mat.node_tree.links.new(node.outputs['Color'],mat.node_tree.nodes.get('Principled BSDF').inputs['Base Color'])
cube=bpy.data.objects['Cube'];cube.data.materials.clear();cube.data.materials.append(mat)
bpy.ops.wm.save_as_mainfile(filepath=TARGET)
""".replace("TARGET", repr(str(textured)))
    subprocess.run([env.get("AE_BLENDER_EXE") or shutil.which("blender"), "--background",
                    "--factory-startup", "--disable-autoexec","--python-exit-code","1","--python-expr",setup],
                   env=env,check=True,timeout=60,stdout=subprocess.DEVNULL)
    packed = json.loads(call(textured,"preview").read_text())
    assert packed["textures"][0]["width"] == 2
    assert set(base64.b64decode(packed["textures"][0]["rgba"])[0::4]) == {0,255}
    assert any(face["texture"] == 0 and len(face["uv"]) == 3 for face in packed["faces"])
    exported = call(textured, "glb")
    generated = data/"generated-models"/"packed-colour.glb"
    generated.parent.mkdir(exist_ok=True)
    exported.replace(generated)
    digest = hashlib.sha256(generated.read_bytes()).hexdigest()
    result = subprocess.check_output(helper+[str(generated),"preview",digest],cwd=ROOT,env=env,text=True,timeout=120)
    assert json.loads(Path(json.loads(result)["path"]).read_text())["textures"]
    textured.unlink()
    print("Real Blender produced UV and packed texture pixels for both a blend file and a receipt-bound GLB")
    assert call(scene, "glb").read_bytes().startswith(b"glTF")
    assert call(scene, "fbx").read_bytes().startswith(b"Kaydara FBX Binary")
    assert not any(p.name.endswith(".blend") for p in data.iterdir())
    for style,count,bone in [("R6",6,"Right Arm"),("R15",15,"RightHand")]:
        rig=call(ROOT/f"templates/{style}.json","generate")
        details=json.loads(call(rig,"inspect").read_text())
        skeleton=details["rigs"][0]
        assert len(skeleton["bound_meshes"])==count and len(skeleton["bones"])==count+1
        assert skeleton["bones"][bone] and details["actions"]
        data=call(rig,"glb").read_bytes()
        chunk=int.from_bytes(data[12:16],"little")
        document=json.loads(data[20:20+chunk])
        assert document["skins"] and document["animations"]
        assert any(n.get("name")==bone for n in document["nodes"])
        assert call(rig,"fbx").read_bytes().startswith(b"Kaydara FBX Binary")
    print("Both Blender skeletons exported bound meshes and bone animation; Roblox avatar import remains untested.")
    print(f"Real Blender generate, inspect, preview, GLB and FBX passed ({len(preview)} triangles)")


def wait_until(req, path, predicate, timeout=25):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        state = req(path)
        if predicate(state):
            return state
        time.sleep(.1)
    raise AssertionError((path, state))


def check_collaboration(req, folder):
    req("/v1/queue/pause", {"paused": False})
    art = req("/v1/artist/plan", {"brief": "Test an original Roblox diamond icon"}, status=202)
    art_path = f"/v1/artist/{art['task']}/review"
    review = wait_until(req, art_path, lambda state: state["status"] not in ("queued", "running"))
    assert review["ready"] and review["shapes"][0]["kind"] == "diamond", review
    approved = {"task_id": art["task"], "approved": True, "result_hash": review["result_hash"]}
    req("/v1/artist/render", dict(approved, result_hash="stale"), status=409)
    png = req("/v1/artist/render", approved)
    assert Path(png["path"]).read_bytes().startswith(b"\x89PNG")
    art_copy = folder/"project"/"FixtureIcon.PNG"
    shutil.copyfile(png["path"],art_copy)
    saved_image = req("/v1/library/reusable", {"path":"FixtureIcon.PNG"})
    req(f"/v1/library/reusable/{saved_image['id']}/add", {"destination":"ReusedIcon.png","digest":saved_image["digest"]})
    assert (folder/"project"/"ReusedIcon.png").read_bytes() == art_copy.read_bytes()
    staged = req("/v1/roblox/uploads", {"source": png["upload_source"], "kind": "Image",
                 "name": "Fixture icon", "description": "Local approval test",
                 "task_id": art["task"], "rights_confirmed": True}, status=202)
    upload = f"/v1/roblox/uploads/{staged['id']}"
    thumb = req(upload + "/thumbnail")
    assert thumb["review_hash"] == staged["review_hash"]
    assert bytes.fromhex(thumb["png"]).startswith(b"\x89PNG")
    req(upload + "/decision", {"decision": "approve", "review_hash": "stale"}, status=409)
    assert req(upload + "/decision", {"decision": "reject", "review_hash": staged["review_hash"]})["state"] == "rejected"

    av = req("/v1/audiovisual/plan", {"brief": "Create coordinated Roblox slash timing"}, status=202)
    av_path = f"/v1/audiovisual/{av['workflow']}"
    assert req("/v1/audiovisual")[0]["workflow"] == av["workflow"]
    reviewed = wait_until(req, av_path, lambda state: state["ready_for_owner_review"])
    assert reviewed["cues"][0]["kind"] == "slash"
    req(av_path + "/render", {"approved": True, "plan_hash": "stale"}, status=409)
    rendered = req(av_path + "/render", {"approved": True, "plan_hash": reviewed["plan_hash"]})
    assert rendered["upload_source"].startswith("sfx/")
    assert Path(rendered["path"]).read_bytes()[:4] == b"RIFF"

    brief = {"title": "Fixture release checks", "brief": "Review supplied Roblox release requirements",
             "departments": ["qa-engineer"], "qa": "none"}
    preview = req("/v1/studio/missions/preview", brief)
    mission = req("/v1/studio/missions", dict(brief, preview_hash=preview["preview_hash"]), status=202)
    mission_path = f"/v1/studio/missions/{mission['workflow']}"
    planned = wait_until(req, mission_path, lambda state: state["plan_ready"])
    req(mission_path + "/decision", {"phase": "plan", "decision": "approve", "snapshot_hash": planned["plan_hash"]})
    delivered = wait_until(req, mission_path, lambda state: state["delivery_ready"])
    req(mission_path + "/decision", {"phase": "delivery", "decision": "approve", "snapshot_hash": delivered["delivery_hash"]})
    board = req("/v1/studio/evidence-board")
    assert len(board["agents"]) == 24
    assert board["agents"][0] == {"agent": "qa-engineer", "applied_receipts": 0, "accepted_deliverables": 1}
    req("/v1/queue/pause", {"paused": True})
    print("Company approval ledger, actual PNG/WAV rendering and local Roblox staging passed")


def check_company_chat(req, folder, calls):
    handbook = folder/"vault"/"Ae Studio Academy"/"Handbooks"/"creative-director.md"
    handbook.parent.mkdir(parents=True)
    handbook.write_text("Imported Academy standard: preserve the approved neutral palette.",encoding="utf-8")
    source = folder/"project"/"Lighting.txt"
    source.write_text("Expected approved lighting: warm amber with neutral shadows.",encoding="utf-8")
    import hashlib
    private_content = b"DRZ fixture private attachment marker"
    digest = hashlib.sha256(private_content).hexdigest()
    private_folder = folder / "local-imports" / digest[:32]
    private_folder.mkdir(parents=True, exist_ok=True)
    (private_folder / "PrivateNotes.txt").write_bytes(private_content)
    receipt = dict(id=digest[:32], name="PrivateNotes.txt", digest=digest, bytes=len(private_content))
    req("/v1/queue/pause", {"paused": True})
    result = req("/v1/company/chat", {"instruction":"Improve the Roblox visuals", "mode":"solo",
                 "references":["Lighting.txt"],"imports":[receipt],"inspect_studio":True}, status=202)
    path = f"/v1/company/chat/{result['thread']}"
    detail = req(path)
    assert len(detail["tasks"]) == 1 and detail["tasks"][0]["agent"] == "creative-director"
    assert detail["context"]["references"][0]["path"] == "Lighting.txt"
    assert detail["context"]["studio_inspection"] == "observed", detail["context"]
    assert detail["context"]["studio_status"] == [{"tool":"get_studio_state","text":"fixture only"}]
    before = len(calls)
    req("/v1/queue/pause", {"paused": False})
    detail = wait_until(req, path, lambda state: state["plan_ready"])
    request = calls[-1]["messages"][-1]["content"]
    assert len(calls) == before+1 and "warm amber with neutral shadows" in request
    assert "Ae Studio Academy handbook for creative-director" in request
    assert "Imported Academy standard" in request
    academy = req("/v1/academy/creative-director")
    assert academy["source"] == "Ae Studio Academy/Handbooks/creative-director.md"
    assert any(e["kind"]=="academy" and json.loads(e["detail"])["revision"]==academy["revision"] for e in detail["trace"])
    assert "fixture only" in request
    assert "PrivateNotes.txt" not in request and private_content.decode() not in request
    assert "Fixture output" in detail["tasks"][0]["result"]
    decision = f"/v1/studio/missions/{result['workflow']}/decision"
    req(decision,{"phase":"plan","decision":"approve","snapshot_hash":detail["plan_hash"]})
    final = req(path)
    assert final["delivery_ready"] and final["actual_game_changes_verified"] is False
    req(decision,{"phase":"delivery","decision":"approve","snapshot_hash":final["delivery_hash"]})
    assert req(path)["stage"] == "accepted_advisory" and len(calls) == before+1
    print("CEO chat routed the actual project reference and Academy handbook to one loopback model call")
    approved = req("/v1/company/chat", {"instruction":"Improve the Roblox visuals", "mode":"solo",
        "imports":[receipt], "share_imports":True}, status=202)
    wait_until(req, f"/v1/company/chat/{approved['thread']}", lambda state: state["plan_ready"])
    request = calls[-1]["messages"][-1]["content"]
    assert private_content.decode() in request
    print("Loopback provider received the private excerpt only after consent")
    collab = req("/v1/company/chat",{"instruction":"Create a gamepass icon with a silver badge","mode":"team"},status=202)
    collaborate = f"/v1/company/chat/{collab['thread']}"
    ready = wait_until(req, collaborate, lambda state: state["plan_ready"])
    assert len(ready["tasks"]) == 3 and len(ready["assistance"]) == 1
    assert ready["assistance"][0]["expertise"] == "creative-director"
    assert any(e["kind"]=="academy" for e in ready["trace"])
    assert all(t["agent"]!="qa-engineer" for t in ready["tasks"])
    decision = f"/v1/studio/missions/{collab['workflow']}/decision"
    req(decision,{"phase":"plan","decision":"approve","snapshot_hash":ready["plan_hash"],
         "feedback":"Use a matte finish and keep the badge outline readable"})
    final = wait_until(req,collaborate,lambda state:state["delivery_ready"])
    request = calls[-1]["messages"][-1]["content"]
    assert "Use a matte finish" in request and "Approved planning handoff from creative-director" in request
    assert final["reviews"][0]["decision"] == "approve"
    artist = next(t["id"] for t in final["tasks"] if t["agent"]=="artist" and t["phase"]=="delivery")
    review_path = f"/v1/artist/{artist}/review"
    pending=req(review_path)
    assert not pending["ready"]
    preview=req(f"/v1/artist/{artist}/thumbnail")
    assert preview["result_hash"]==pending["result_hash"]
    assert bytes.fromhex(preview["png"]).startswith(b"\x89PNG\r\n\x1a\n")
    req(decision,{"phase":"delivery","decision":"approve","snapshot_hash":final["delivery_hash"]})
    reviewed = req(review_path)
    assert reviewed["ready"], reviewed
    rendered = req("/v1/artist/render",{"task_id":artist,"approved":True,"result_hash":reviewed["result_hash"]})
    assert Path(rendered["path"]).read_bytes().startswith(b"\x89PNG\r\n\x1a\n")
    gallery = req("/v1/library/generated")
    entry = next(a for a in gallery if a["source"]==rendered["upload_source"])
    export = f"/v1/library/generated/{entry['id']}/export"
    copy = {"destination":"CompanyArt.png","digest":entry["digest"]}
    req(export,copy)
    assert (folder/"project"/copy["destination"]).read_bytes() == Path(rendered["path"]).read_bytes()
    req(export,copy,status=409)
    print("Company artist delivered a renderable recipe. The accepted delivery produced a local PNG.")
    print("Bounded specialist assistance and CEO review notes reached the delivery task")
    image = folder/"project"/"Reference.jpg"
    shutil.copyfile(ROOT/"src"/"desktop_assets"/"project-concept.jpg",image)
    image_mission = req("/v1/company/chat", {"instruction":"Review these Roblox visuals",
        "mode":"solo","references":["Reference.jpg"],"analyze_images":True},status=202)
    image_path = f"/v1/company/chat/{image_mission['thread']}"
    wait_until(req,image_path,lambda state:state["plan_ready"])
    payload = calls[-1]["messages"][-1]["content"]
    url = next(part["image_url"]["url"] for part in payload if part["type"]=="image_url")
    assert url.startswith("data:image/jpeg;base64,")
    assert base64.b64decode(url.split(",",1)[1]) == image.read_bytes()
    print("Company vision route received the exact approved reference bytes")
    if os.name != "nt" and os.environ.get("AE_LUAU_COMPILE"):
        target=folder/"project"/"Scoped.luau"
        target.write_text("return 11",encoding="utf-8")
        check_mission = req("/v1/company/chat", {"instruction":"Prepare MissionCompilerCheck Luau script","propose_script":True,"references":["Scoped.luau"]},status=202)
        check_path = f"/v1/company/chat/{check_mission['thread']}"
        decision = f"/v1/studio/missions/{check_mission['workflow']}/decision"
        ready = wait_until(req,check_path,lambda state:state["plan_ready"])
        req(decision,{"phase":"plan","decision":"approve","snapshot_hash":ready["plan_hash"]})
        ready = wait_until(req,check_path,lambda state:state["delivery_ready"])
        owner = next(task["id"] for task in ready["tasks"] if task["phase"]=="delivery")
        stage = f"/v1/company/deliveries/{owner}/stage"
        req(stage, {}, status=400)
        accepted = req(decision,{"phase":"delivery","decision":"approve","snapshot_hash":ready["delivery_hash"]})
        assert isinstance(accepted["proposal"], int) and accepted["changes_applied"] is False, accepted
        assert target.read_text() == "return 11"
        changes = req(check_path)["project_changes"]
        assert changes == [{"id":accepted["proposal"],"task":owner,"path":"Scoped.luau",
                            "state":"pending","recorded_write_hash":None}], changes
        verify=ready["trace"]
        assert [json.loads(e["detail"])["status"] for e in verify if e["kind"]=="delivery_syntax"]==["passed","failed"]
        assert sum(e["kind"]=="compiler_revision" for e in verify)==1
        target.write_text("return 12",encoding="utf-8")
        req(stage,{},status=409)
        scoped=f"/v1/proposals/{accepted['proposal']}"
        req(scoped+"/apply",{},status=409)
        target.write_text("return 11",encoding="utf-8")
        staged=req(stage,{})
        assert staged["id"]==accepted["proposal"] and target.read_text()=="return 11"
        receipt = req(scoped+"/apply",{})
        assert receipt["state"]=="applied" and target.read_text()=="return 23"
        assert req(check_path)["project_changes"][0]["recorded_write_hash"] == receipt["hash"]
        assert req(scoped+"/rollback",{})["state"]=="rolled_back" and target.read_text()=="return 11"
        assert req(check_path)["project_changes"][0]["state"] == "rolled_back"
        args = {"task_id":owner,"path":"MissionCheck.LUAU","base_hash":"missing"}
        failed = req("/v1/proposals",dict(args,content="local = broken"))
        req(f"/v1/proposals/{failed['id']}/apply",{},status=400)
        assert not (folder/"project"/"MissionCheck.LUAU").exists()
        fixed = req("/v1/proposals",dict(args,content="return 42"))
        proposal_url = f"/v1/proposals/{fixed['id']}"
        assert req(proposal_url+"/apply",{})["state"]=="applied"
        assert (folder/"project"/"MissionCheck.LUAU").read_text()=="return 42"
        evidence = req(check_path)
        checks = [json.loads(e["detail"])["status"] for e in evidence["trace"] if e["kind"]=="luau_check"]
        assert checks[:2] == ["passed","failed"] and not evidence["actual_game_changes_verified"]
        assert req(proposal_url+"/rollback",{})["state"]=="rolled_back"
        assert not (folder/"project"/"MissionCheck.LUAU").exists()
        print("Mission proposal rejected invalid Luau, applied corrected Luau, and rolled back the actual file")




def check_katana_runtime(req, folder):
    target = folder / "project" / "Katana.luau"
    original = "return {abilities=function() return 3 end}"
    target.write_text(original, encoding="utf-8")
    spec = target.with_suffix(".regression.json")
    spec.write_text(json.dumps({"cases":[{
        "name":"five-abilities","function":"abilities","args":[],"expected":5
    }]}), encoding="utf-8")
    mission = req("/v1/company/chat", {"instruction":"KatanaRuntimeCheck correct the scoped flame katana Luau module",
        "propose_script":True, "references":[target.name,spec.name]}, status=202)
    thread = f"/v1/company/chat/{mission['thread']}"
    decision = f"/v1/studio/missions/{mission['workflow']}/decision"
    plan = wait_until(req, thread, lambda state: state["plan_ready"])
    assert plan["context"]["edit_reference"]["regression"]["cases"][0]["expected"] == 5
    spec.write_text('{"cases":[]}', encoding="utf-8") # approval is bound to the attachment snapshot
    req(decision, {"phase":"plan","decision":"approve","snapshot_hash":plan["plan_hash"]})
    delivery = wait_until(req, thread, lambda state: state["delivery_ready"])
    runtime = [json.loads(e["detail"]) for e in delivery["trace"] if e["kind"] == "delivery_regression"]
    assert [entry["status"] for entry in runtime] == ["passed", "failed"], runtime
    assert "wrong return value" in runtime[1]["detail"]
    accepted = req(decision, {"phase":"delivery","decision":"approve","snapshot_hash":delivery["delivery_hash"]})
    assert target.read_text() == original
    task = next(row for row in delivery["tasks"] if row["phase"] == "delivery")["id"]
    wrong = req("/v1/proposals", {"task_id":task, "path":target.name,
        "base_hash":plan["context"]["edit_reference"]["digest"],
        "content":"return {abilities=function() return 4 end}"})
    req(f"/v1/proposals/{wrong['id']}/apply", {}, status=400)
    assert target.read_text() == original
    proposal = f"/v1/proposals/{accepted['proposal']}"
    applied = req(proposal + "/apply", {})
    memory = applied["test_memory"]
    assert memory["status"] == "recorded" and len(memory["receipt"]) == 64
    receipt_file, = (folder/"vault").rglob(memory["receipt"]+".md")
    suite_digest = next(line.split()[-1] for line in receipt_file.read_text().splitlines() if line.startswith("Test suite SHA-256:"))
    def search_receipts():
        return [n for n in req("/v1/memory/search", {"query":suite_digest}) if n.get("evidence_kind") == "standalone_regression"]
    assert "still matches" in search_receipts()[0]["excerpt"]
    assert target.read_text() == "return {abilities=function() return 5 end}"
    assert not req(thread)["actual_game_changes_verified"]
    req(proposal + "/rollback", {})
    assert target.read_text() == original
    assert "Historical result" in search_receipts()[0]["excerpt"]
    with receipt_file.open("a") as file:
        file.write("Altered note")
    assert not search_receipts()
    print("Real standalone Luau caught a behavior defect, retested a fixture-authored correction, rejected a bad apply, and verified rollback")


def check_project_director(req):
    policy = req("/v1/settings/ai")["policy"]
    policy["caps"]["freellmapi"]["daily"] = 60
    req("/v1/settings/ai",policy)
    req("/v1/queue/pause",{"paused":False})
    sent = req("/v1/company/chat",{"instruction":"DirectorParallelFixture improve visuals"},status=202)
    path = f"/v1/company/chat/{sent['thread']}"
    ready = wait_until(req,path,lambda state:state["plan_ready"])
    assert ready["context"]["director"]["status"] == "model_plan",ready
    plan = ready["tasks"]
    assert [task["agent"] for task in plan[:3]] == ["artist","technical-artist","qa-engineer"]
    assert plan[0]["depends_on"] == plan[1]["depends_on"] == []
    assert set(plan[2]["depends_on"]) == {plan[0]["id"],plan[1]["id"]}
    decision = f"/v1/studio/missions/{sent['workflow']}/decision"
    req(decision,{"phase":"plan","decision":"approve","snapshot_hash":ready["plan_hash"]})
    ready = wait_until(req,path,lambda state:state["delivery_ready"])
    correction,recheck = ready["tasks"][-2:]
    assert len(ready["tasks"]) == len(plan)+2,ready
    assert correction["agent"]=="artist" and recheck["agent"]=="qa-engineer"
    assert correction["id"] in recheck["depends_on"]
    req(decision,{"phase":"delivery","decision":"approve","snapshot_hash":ready["delivery_hash"]})
    assert req(path)["stage"] == "accepted_advisory"
    print("Project Director produced an actual fixture DAG, parallel specialists overlapped, and QA queued one correction and recheck")

def check_fire_sword_plan(req):
    req("/v1/queue/pause", {"paused": True})
    sent = req("/v1/company/chat", {
        "instruction": "Create a high-quality flame katana with a custom 3D model, R6 combat animations, "
                       "five functional abilities, custom flame VFX, synchronized SFX and mobile-compatible controls."
    }, status=202)
    path = f"/v1/company/chat/{sent['thread']}"
    detail = req(path)
    plan = detail["tasks"]
    assert len(plan) <= detail["task_limit"]
    planning = {}
    delivery = {}
    for task in plan:
        (planning if task["phase"] == "planning" else delivery).setdefault(task["agent"], task)
    assert {"claude", "codex", "game-designer", "technical-artist", "vfx-designer",
            "sfx-designer", "performance-engineer", "security-engineer", "qa-engineer"} <= planning.keys(), plan
    assert planning["claude"]["depends_on"] == planning["vfx-designer"]["depends_on"] == [planning["game-designer"]["id"]]
    assert planning["vfx-designer"]["id"] in planning["sfx-designer"]["depends_on"]
    assert delivery["claude"]["id"] in delivery["codex"]["depends_on"]
    assert delivery["codex"]["id"] in delivery["qa-engineer"]["depends_on"]
    assert detail["actual_game_changes_verified"] is False
    req(path + "/control", {"expected_revision": 1, "command": "stop"})
    print("Exact flame-katana acceptance prompt produced a bounded dependency plan in the fixture")

def check_local_qa_correction(req, calls):
    sent = req("/v1/company/chat", {
        "instruction": "LocalQaFixture create a gamepass icon",
        "mode": "quality",
    }, status=202)
    path = f"/v1/company/chat/{sent['thread']}"
    decision = f"/v1/studio/missions/{sent['workflow']}/decision"
    planned = wait_until(req, path, lambda state: state["plan_ready"])
    assert planned["context"]["director"]["status"] == "local_routing"
    req(decision, {"phase": "plan", "decision": "approve", "snapshot_hash": planned["plan_hash"]})
    final = wait_until(req, path, lambda state: state["delivery_ready"])
    assert len(final["tasks"]) == len(planned["tasks"]) + 2
    correction, recheck = final["tasks"][-2:]
    assert correction["agent"] == "artist" and recheck["agent"] == "qa-engineer"
    assert correction["id"] in recheck["depends_on"]
    release = next(task for task in final["tasks"] if task["phase"] == "delivery" and task["agent"] == "release-manager")
    assert recheck["id"] in release["depends_on"]
    assert f"qa-engineer task {recheck['id']}:" in calls[-1]["messages"][-1]["content"]
    assert not final["actual_game_changes_verified"]
    print("Locally routed missions schedule a bounded correction and recheck before release review")

def check_checkpoints(req, folder):
    project = folder / "project"
    scripts = project / "src"
    scripts.mkdir()
    game = scripts / "Inventory.luau"
    game.write_text("return 10\n", encoding="utf-8")
    (project/"module.json").write_text('{"version":1}', encoding="utf-8")
    req("/v1/checkpoints", {"label": "Unsafe paths", "paths": ["../secret.txt"]}, status=400)
    assert req("/v1/checkpoints") == []
    saved = req("/v1/checkpoints", {"label": "Before balance changes", "paths": ["src/Inventory.luau","module.json"]})
    path = f"/v1/checkpoints/{saved['checkpoint']}"
    assert req(path)["paths"] == ["module.json","src/Inventory.luau"]
    game.write_text("return 12\n", encoding="utf-8")
    args = {"path": "src/Inventory.luau"}
    compare = req(path + "/compare", args)
    assert compare["changed"] and compare["before"].strip() == "return 10" and compare["current"].strip() == "return 12"
    game.write_text("return 14\n", encoding="utf-8")
    req(path+"/restore", dict(args, current_hash=compare["current_hash"]), status=409)
    assert game.read_text(encoding="utf-8").strip() == "return 14"
    current = req(path + "/compare", args)
    assert req(path+"/restore", dict(args, current_hash=current["current_hash"]))["state"] == "restored"
    assert game.read_text(encoding="utf-8").strip() == "return 10"
    reusable = req("/v1/library/reusable", {"path":"src/Inventory.luau"})
    assert req("/v1/library/reusable", {"path":"src/Inventory.luau"})["id"] == reusable["id"]
    copy_path = f"/v1/library/reusable/{reusable['id']}/add"
    req(copy_path,{"destination":"../outside.luau","digest":reusable["digest"]},status=400)
    req(copy_path,{"destination":"src/Copy.luau","digest":"stale"},status=400)
    req(copy_path,{"destination":"src/Copy.luau","digest":reusable["digest"]})
    assert (scripts/"Copy.luau").read_bytes() == game.read_bytes()
    req(copy_path,{"destination":"src/Copy.luau","digest":reusable["digest"]},status=409)
    lab = req(path + "/lab", {})
    clone = Path(lab["project"]) / "src" / "Inventory.luau"
    assert clone.read_bytes() == game.read_bytes()
    clone.write_text("return 99\n", encoding="utf-8")
    assert game.read_text(encoding="utf-8").strip() == "return 10"
    profile = json.loads((Path(lab["workspace"])/"Workspace"/"workspace.json").read_text(encoding="utf-8"))
    assert Path(profile["project"]).resolve() == Path(lab["project"]).resolve()
    assert Path(profile["vault"]).resolve() == Path(lab["vault"]).resolve()
    clone.write_bytes(game.read_bytes())
    baseline = req(path+"/lab/check", {"lab_id":lab["lab_id"]})["results"]
    assert baseline[0]["status"] == "passed", baseline
    assert baseline[1]["status"] == ("passed" if os.environ.get("AE_LUAU_COMPILE") else "skipped"), baseline
    (Path(lab["project"])/"module.json").write_text('{"version":', encoding="utf-8")
    clone.write_text("local = broken syntax", encoding="utf-8")
    checked = req(path+"/lab/check", {"lab_id":lab["lab_id"]})["results"]
    assert checked[0]["status"] == "failed" and checked[0]["hash"] != baseline[0]["hash"], checked
    if os.environ.get("AE_LUAU_COMPILE"):
        assert checked[1]["status"] == "failed" and "Expected" in checked[1]["detail"], checked
        clone.write_bytes(game.read_bytes())
        (Path(lab["project"])/"module.json").write_bytes((project/"module.json").read_bytes())
        verified = req(path+"/lab/check", {"lab_id":lab["lab_id"]})["results"]
        assert [row["status"] for row in verified] == ["passed","passed"], verified
        assert [row["hash"] for row in verified] == [row["hash"] for row in baseline], verified
        print("Real Luau compiler detected invalid syntax and verified the restored source")
    print("Scoped checkpoints, stale restore rejection and physically isolated lab file copy passed")

def check_workspace_selection(req, folder):
    profile = folder / "workspace.json"
    project = folder / "Other Game"
    vault = folder / "vault"
    project.mkdir()
    req("/v1/projects/next", {"project": "relative", "vault": str(vault)}, status=400)
    saved = req("/v1/projects/next", {"project": str(project), "vault": str(vault)})
    assert saved["state"] == "saved_for_next_launch", saved
    persisted = json.loads(profile.read_text(encoding="utf-8"))
    for key, directory in (("project", project), ("vault", vault)):
        # Rust canonicalization can emit \\?\ paths on Windows. Check the
        # actual directory identity instead of comparing path spellings.
        assert Path(saved[key]).is_absolute() and Path(saved[key]).samefile(directory), saved
        assert Path(persisted[key]).is_absolute() and Path(persisted[key]).samefile(directory), persisted

    # A canonical path from the API must round-trip through workspace selection.
    alias = req("/v1/projects/next", persisted)
    assert Path(alias["project"]).samefile(project), alias
    nested = project / "Notes"
    nested.mkdir()
    before = profile.read_bytes()
    req("/v1/projects/next", {"project": str(project), "vault": str(nested)}, status=400)
    req("/v1/projects/next", {"project": str(project), "vault": str(project)}, status=400)
    assert profile.read_bytes() == before
    assert Path(req("/v1/project")["project"]).samefile(folder / "project")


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
            assert resource["max_workers"] == 2 and 0 <= resource["effective_workers"] <= 2, resource
            tools = req("/v1/tools/status")
            assert tools["studio_mcp"] == "configured", tools
            if env.get("AE_LUAU_COMPILE"):
                assert tools["luau"] == "detected", tools
            assert req("/v1/queue/pause", {"paused": True})["paused"]
            check_workspace_selection(req, folder)
            check_checkpoints(req, folder)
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

            req("/v1/agents/codex/mascot",{"family":"unknown"},status=400)
            req("/v1/agents/codex/mascot",{"family":"astra"})
            assert next(a for a in req("/v1/agents") if a["id"]=="codex")["mascot"]=="astra"
            archive = {"id":"retired","markdown":"uniqueobsoleteword"}
            saved_archive = req("/v1/memory/verified",archive)
            inspected = req("/v1/memory/verified/retired")
            assert inspected["markdown"] == archive["markdown"] and inspected["revision"] == saved_archive["revision"]
            req("/v1/memory/verified/retired/archive", {"expected":"stale"},status=409)
            req("/v1/memory/verified/retired/archive", {"expected":inspected["revision"]})
            assert not req("/v1/memory/search",{"query":"uniqueobsoleteword"})

            profile = {"id": "custom-quest", "name": "Quest specialist", "lead": "codex", "model": "fixture-model",
                       "instructions": "Review progression constraints.", "skills": ["roblox-engineering"]}
            req("/v1/agents/profiles", profile)
            assert next(p for p in req("/v1/agents") if p["id"] == profile["id"])["model"] == "fixture-model"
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

            check_scripted_studio_regression(req, folder)
            checked = req("/v1/providers/check", {"key": KEY, "authorize_configuration": True})
            req("/v1/providers/activate", {"provider": "freellmapi", "model": MODELS[0],
                                         "confirm_free": True, "discovery": checked["discovery"]})
            selected = req("/v1/tools/begin", {"tool": "blender"})
            boss = req("/v1/company/chat", {"instruction":"Review lighting configuration", "mode":"solo",
                      "inspect_studio":True}, status=202)
            path = f"/v1/company/chat/{boss['thread']}"
            assert req(path)["context"]["studio_inspection"] == "blocked"
            req(path+"/control", {"command":"stop","expected_revision":1})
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
            check_collaboration(req, folder)
            check_company_chat(req, folder, sent)
            if os.name != "nt" and os.environ.get("AE_LUAU_COMPILE"):
                check_katana_runtime(req, folder)
            check_project_director(req)
            if os.name!="nt" and "--blender" in sys.argv:
                req("/v1/providers/claude/enable-cli",{})
                mission=req("/v1/company/chat",{"mode":"economy","instruction":"ModelDeliveryVerification model an R6 flame katana with a slash animation"},status=202)
                thread=f"/v1/company/chat/{mission['thread']}"
                review=f"/v1/studio/missions/{mission['workflow']}/decision"
                planned=wait_until(req,thread,lambda s:s["plan_ready"])
                req(review,{"phase":"plan","decision":"approve","snapshot_hash":planned["plan_hash"]})
                delivered=wait_until(req,thread,lambda s:s["delivery_ready"])
                task=next(t["id"] for t in delivered["tasks"] if t["phase"]=="delivery")
                route=f"/v1/company/models/{task}"
                req(route,status=400)
                req(review,{"phase":"delivery","decision":"approve","snapshot_hash":delivered["delivery_hash"]})
                recipe=req(route)
                req(route,{"revision":"stale"},status=409)
                model=req(route,{"revision":recipe["revision"]})
                asset=next(a for a in req("/v1/library/generated") if a["source"]==model["source"])
                path = Path(asset["path"])
                original = path.read_bytes()
                assert original[:4] == b"glTF" and not model["runtime_verified"] and not model["reused"]
                json_length = int.from_bytes(original[12:16], "little")
                scene = json.loads(original[20:20 + json_length])
                blade = next(node for node in scene["nodes"] if node.get("name") == "Flame Katana Blade")
                assert "mesh" in blade and "skin" in blade
                assert scene["animations"] and scene["skins"]
                helper = [sys.executable, str(ROOT/"tools"/"desktop_tools.py"), "blender",
                          str(path), "preview"]
                preview = json.loads(subprocess.check_output(
                    helper + [asset["digest"]], env=env, text=True, timeout=45))
                assert json.loads(Path(preview["path"]).read_text(encoding="utf-8"))
                reused = req(route, {"revision":recipe["revision"]})
                assert reused["reused"] and reused["source"] == model["source"], reused
                path.write_bytes(original[:-1] + bytes([original[-1] ^ 1]))
                assert subprocess.run(helper + [asset["digest"]], env=env, capture_output=True,
                                      timeout=10).returncode != 0
                replaced = req(route, {"revision":recipe["revision"]})
                assert not replaced["reused"] and replaced["source"] != model["source"], replaced
                req("/v1/queue/pause", {"paused": True})
                follow = req("/v1/company/chat", {"thread":mission["thread"],"expected_revision":1,
                    "instruction":"Review the accepted katana render","mode":"review"},status=202)
                handed = req(f"/v1/company/chat/{follow['thread']}")["context"]["artifact_handoffs"]
                assert len(handed) == 1 and handed[0]["source"] == replaced["source"], handed
                copied = folder / "project" / "HandoffKatana.glb"
                req(f"/v1/library/generated/{handed[0]['id']}/export",
                    {"digest":handed[0]["digest"],"destination":copied.name})
                import hashlib
                assert hashlib.sha256(copied.read_bytes()).hexdigest() == handed[0]["digest"]
                req(f"/v1/company/chat/{follow['thread']}/control", {"expected_revision":2, "command":"stop"})
                req("/v1/company/chat", {"instruction":"Reject a changed katana render","mode":"review",
                    "artifact_refs":[{"id":asset["id"],"digest":asset["digest"]}]}, status=409)
                ref = {"id":handed[0]["id"],"digest":handed[0]["digest"]}
                req("/v1/company/chat", {"instruction":"Reject a mismatched receipt","mode":"review",
                    "artifact_refs":[dict(ref,digest="stale")]}, status=409)
                req("/v1/company/chat", {"instruction":"Reject duplicate references","mode":"review",
                    "artifact_refs":[ref,ref]}, status=400)
                attached = req("/v1/company/chat", {"instruction":"Review an existing render in a new mission",
                    "mode":"review","artifact_refs":[ref]}, status=202)
                assert attached["thread"] != follow["thread"]
                attached_path = f"/v1/company/chat/{attached['thread']}"
                captured = req(attached_path)["context"]["artifact_handoffs"]
                assert captured[0]["owner_attached"] and captured[0]["digest"] == ref["digest"]
                req("/v1/queue/pause", {"paused": False})
                wait_until(req, attached_path, lambda state: state["plan_ready"])
                assert captured[0]["digest"] in sent[-1]["messages"][-1]["content"]
                req(attached_path+"/control", {"expected_revision":1, "command":"stop"})
                print("A separate company mission received the owner-selected real GLB receipt; bad and duplicate references were rejected")
                print("Company follow-up inherited only the verified Blender artifact and exported its exact bytes")
                print("Real Blender exported a custom katana mesh with an R6 skin and slash animation. GLB reuse required matching bytes.")

            check_local_qa_correction(req, sent)
            if os.name != "nt":
                policy=req("/v1/settings/ai")["policy"]
                policy["specialist_cli"]="codex"
                req("/v1/settings/ai",policy)
                routed=req("/v1/company/chat",{"instruction":"SharedAccountVerification review the evidence","mode":"review"},status=202)
                reviewed=wait_until(req,f"/v1/company/chat/{routed['thread']}",lambda state:state["plan_ready"])
                assert reviewed["tasks"][0]["agent"]=="qa-engineer" and "CLI fixture received" in reviewed["tasks"][0]["result"]
                print("QA used the selected shared CLI with its own Academy handbook")
            check_fire_sword_plan(req)
    print("Live local workflow, vault, profiles, external tool exclusion and vision fixture passed")


def check_new_rojo_script(binary):
    if os.name == "nt" or not os.environ.get("AE_LUAU_COMPILE"):
        return
    with tempfile.TemporaryDirectory() as temp, fixture_gateway() as (port, _):
        folder = Path(temp)
        with live_backend(binary, folder, port) as (req, _):
            project = folder / "project"
            (project / "src/server").mkdir(parents=True)
            config = project / "default.project.json"
            mapping = json.dumps({"name":"Disposable", "tree":{"$className":"DataModel",
                "ServerScriptService":{"Server":{"$path":"src/server"}}}})
            config.write_text(mapping)
            policy = req("/v1/settings/ai")["policy"]
            policy["specialist_cli"] = None
            req("/v1/settings/ai", policy)
            req("/v1/providers/codex/enable-cli", {})
            req("/v1/queue/pause", {"paused":False})
            sent = req("/v1/company/chat", {"instruction":"Create a Luau script for MissionCompilerCheck"}, status=202)
            path = f"/v1/company/chat/{sent['thread']}"
            decide = f"/v1/studio/missions/{sent['workflow']}/decision"
            plan = wait_until(req, path, lambda s:s["plan_ready"])
            edit = plan["context"]["edit_reference"]
            target = project / edit["path"]
            assert edit["digest"] == "missing" and not target.exists()
            assert edit["studio_path"] == "game.ServerScriptService.Server." + target.name.removesuffix(".server.luau")
            req(decide, {"phase":"plan","decision":"approve","snapshot_hash":plan["plan_hash"]})
            ready = wait_until(req, path, lambda s:s["delivery_ready"])
            accepted = req(decide, {"phase":"delivery","decision":"approve","snapshot_hash":ready["delivery_hash"]})
            proposal = f"/v1/proposals/{accepted['proposal']}"
            req("/v1/queue/pause", {"paused":True})
            config.write_text(mapping+" ")
            req(proposal+"/apply", {}, status=409)
            config.write_text(mapping)
            target.write_text("external edit")
            req(proposal+"/apply", {}, status=409)
            assert target.read_text() == "external edit"
            target.unlink()
            req(proposal+"/apply", {})
            assert target.read_text() == "return 23"
            report = req("/v1/project/health")
            assert report["checked"] == 1 and not report["findings"]
            req(proposal+"/rollback", {})
            assert not target.exists()
            print("Rojo-mapped script creation, changed mapping/file rejection, real compiler check and rollback passed with a CLI fixture")


def check_cli_accounts(binary):
    if os.name == "nt":
        return
    with tempfile.TemporaryDirectory() as temp, fixture_gateway() as (port, _):
        folder = Path(temp)
        with live_backend(binary, folder, port, account_fixture=True) as (req, _):
            state_file = folder / "codex-fixture.state"
            cli = folder / "codex-fixture"
            endpoint = "/v1/providers/codex/account"

            def state(expected, agent="codex"):
                return wait_until(req, "/v1/providers", lambda result:
                    result[agent]["account"]["state"] == expected and not result[agent]["account"]["busy"])[agent]

            existing = state("signed_in")
            assert existing["enabled"] and existing["account"]["version"] == "codex-cli 0.0.1"
            assert "invalid" in state("connection_failed", "claude")["account"]["detail"]
            req(endpoint, {"action":"test"}, status=400)
            req(endpoint, {"action":"install"}, status=400)
            req(endpoint, {"action":"test","confirmed":True})
            state("connected")
            for mode, expected in [("expired", "authentication_expired"), ("offline", "connection_failed"), ("signed_out", "not_signed_in")]:
                state_file.write_text(mode)
                req(endpoint, {"action":"probe"})
                assert not state(expected)["enabled"]
            req(endpoint, {"action":"login"})
            wait_until(req, "/v1/providers", lambda result: result["codex"]["account"]["state"] == "awaiting_authentication")
            req(endpoint, {"action":"cancel"})
            state("not_signed_in")
            req(endpoint, {"action":"device"})
            state("signed_in")
            state_file.write_text("quota")
            req(endpoint, {"action":"test","confirmed":True})
            state("usage_limit_reached")
            req(endpoint, {"action":"logout","confirmed":True})
            state("not_signed_in")
            cli.rename(folder / "old-codex-cli")
            req(endpoint, {"action":"probe"})
            assert not state("connection_failed")["enabled"]
    print("CLI account fixture verified status detection, consent, cancellation, device fallback, quota, and logout")


if __name__ == "__main__":
    main()
    check_new_rojo_script(Path(sys.argv[1]).resolve())
    check_company_studio_regression(Path(sys.argv[1]).resolve())
    check_cli_accounts(Path(sys.argv[1]).resolve())
