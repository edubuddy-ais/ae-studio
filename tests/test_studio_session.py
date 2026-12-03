"""Exercise the modern Studio contract through a subprocess. Fixture evidence only."""
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'tools'))

import agent_playtest
from mcp_bridge import Client
import desktop_tools
import studio_edits


SERVER = r'''
import base64, json, pathlib, re, sys
path = pathlib.Path(sys.argv[1])
scoped_source = pathlib.Path(sys.argv[2]) if len(sys.argv) > 2 else None
properties = {
    'get_studio_state': {},
    'script_read': {'target_file': {'type':'string'}, 'should_read_entire_file':{'type':'boolean'}},
    'search_game_tree': {'path': {'type': 'string'}},
    'start_stop_play': {'mode': {'type': 'string', 'enum': ['start', 'stop']}},
    'screen_capture': {},
    'get_console_output': {},
    'user_keyboard_input': {'key': {'type': 'string'}},
    'execute_luau': {'code': {'type': 'string'}, 'datamodel_type': {'type': 'string', 'enum': ['Edit']}},
}
state = 'edit'
value = 2
folder = False
console = ''
for line in sys.stdin:
    message = json.loads(line)
    if 'id' not in message:
        continue
    method = message['method']
    if method == 'initialize':
        result = {'protocolVersion': '2025-06-18'}
    elif method == 'tools/list':
        schemas = []
        for name, props in properties.items():
            props = dict(props, studio_id={'type': 'string'})
            schemas.append({'name':name, 'inputSchema':{'type':'object','properties':props,'required':list(props)}})
        result = {'tools': schemas}
    else:
        tool = message['params']['name']
        args = message['params']['arguments']
        assert args['studio_id'] == 'fixture-instance'
        with path.open('a', encoding='utf-8') as log:
            print(json.dumps([tool, args.get('mode')]), file=log)
        if tool == 'script_read':
            assert args['target_file'] == 'game.ServerScriptService.Server.Company_fixture' and args['should_read_entire_file']
            result = {'structuredContent':{'source':'print(1)'}}
        elif tool == 'get_studio_state':
            disconnect = path.with_suffix('.disconnect')
            if disconnect.exists():
                disconnect.unlink()
                sys.exit(0)
            result = {'structuredContent': {'mode':state}}
        elif tool == 'search_game_tree':
            result = {'structuredContent': {'instances':['fixture part']}}
        elif tool == 'start_stop_play':
            state = 'play' if args['mode'] == 'start' else 'edit'
            result = {}
        elif tool == 'get_console_output':
            result = {'content':[{'type':'text','text':console}]}
        elif tool == 'screen_capture':
            assert state == 'play'
            data = base64.b64encode(b'\x89PNG\r\n\x1a\nfixture').decode()
            result = {'content':[{'type':'image','mimeType':'image/png','data':data}]}
        elif tool == 'user_keyboard_input':
            assert state == 'play'
            source = scoped_source.read_text() if scoped_source and scoped_source.is_file() else ''
            frame_ms = 31 if 'return 5' in source and 'fixture repair applied' not in source else 16.5
            console = f'FIXTURE_MOVED\nDRZ_METRIC frame_ms={frame_ms}'
            result = {}
        elif tool == 'execute_luau':
            assert args['datamodel_type'] == 'Edit' and state == 'edit'
            payload = json.loads(bytes(int(item) for item in re.findall(r'\\([0-9]{3})', args['code'])))
            current = value if payload['kind'] == 'property' else folder
            if payload.get('write'):
                if current != payload['expected']:
                    result = {'isError': True}
                    print(json.dumps({'jsonrpc':'2.0','id':message['id'],'result':result}), flush=True)
                    continue
                if payload['kind'] == 'property':
                    value = payload['value']
                else:
                    folder = payload['value']
            result = {'structuredContent':{'value': value if payload['kind'] == 'property' else folder}}
    print(json.dumps({'jsonrpc':'2.0','id':message['id'],'result':result}), flush=True)
'''


class StudioFixtureTests(unittest.TestCase):
    def setUp(self):
        folder = self.enterContext(tempfile.TemporaryDirectory())
        self.root = Path(folder)
        self.project = self.root / 'project'
        self.project.mkdir()
        self.scope = {'project': str(self.project), 'studio_id': 'fixture-instance'}
        script = self.root / 'server.py'
        script.write_text(SERVER, encoding='utf-8')
        self.log = self.root / 'calls.jsonl'
        self.spec = {
            'command': sys.executable, 'args': [str(script), str(self.log)],
            'allowedTools': ['get_studio_state', 'search_game_tree', 'start_stop_play',
                             'screen_capture', 'get_console_output', 'user_keyboard_input', 'execute_luau'],
        }
        self.enterContext(patch.dict(os.environ, {
            'NEXUS_PROJECT': str(self.project), 'NEXUS_DATA': str(self.root),
        }))
        self.config = self.root / 'mcp.json'

    def config_file(self):
        self.config.write_text(json.dumps({'mcpServers':{'Roblox_Studio':self.spec}}), encoding='utf-8')
        return self.config

    def calls(self):
        return [json.loads(line) for line in self.log.read_text(encoding='utf-8').splitlines()] if self.log.exists() else []

    def test_company_inspection_rejects_another_instance_before_any_call(self):
        read = {'tool':'search_game_tree','arguments':{'path':'game.Workspace', 'studio_id':'wrong'}}
        self.spec['companyInspection'] = dict(self.scope, reads=[read])
        with patch.object(desktop_tools, 'CONFIG', self.config_file()):
            with self.assertRaisesRegex(ValueError, 'different Studio instance'):
                desktop_tools.mcp('mcp-status', 'Roblox_Studio')
            self.assertEqual(self.calls(), [])
            read['arguments'].pop('studio_id')
            self.config_file()
            evidence = desktop_tools.mcp('mcp-status', 'Roblox_Studio')
        self.assertEqual([record['tool'] for record in evidence['studio_status']],
                         ['get_studio_state', 'search_game_tree'])

    def test_status_recovers_once_on_a_closed_transport(self):
        self.spec['companyInspection'] = self.scope
        self.log.with_suffix('.disconnect').touch()
        with patch.object(desktop_tools, 'CONFIG', self.config_file()):
            result = desktop_tools.mcp('mcp-status', 'Roblox_Studio')
        self.assertEqual(result['studio_status'][0]['tool'], 'get_studio_state')
        self.assertEqual(self.calls(), [['get_studio_state', None], ['get_studio_state', None]])

    def test_rojo_source_readback_checks_instance_permission_and_exact_bytes(self):
        import hashlib
        path = 'game.ServerScriptService.Server.Company_fixture'
        digest = hashlib.sha256(b'print(1)').hexdigest()
        with Client(self.spec) as client:
            with self.assertRaises(agent_playtest.StudioSourceMismatch):
                agent_playtest.verify_studio_source(client, self.scope, self.spec, (path, digest))
            self.spec['allowedTools'].append('script_read')
            agent_playtest.verify_studio_source(client, self.scope, self.spec, (path, digest))
            with self.assertRaises(agent_playtest.StudioSourceMismatch):
                agent_playtest.verify_studio_source(client, self.scope, self.spec, (path,'0'*64))
        self.assertEqual(self.calls(), [['script_read', None], ['script_read', None]])

    def test_regression_folder_accepts_workspace_path_alias(self):
        alias = self.project / '..'
        with patch.object(desktop_tools, 'DATA', alias):
            self.assertEqual(desktop_tools.regression_folder(),
                             self.root.resolve() / 'company-regressions')

    def test_regression_folder_rejects_redirected_child(self):
        folder = self.root.resolve() / 'company-regressions'
        resolve = Path.resolve

        def redirected(path, *args, **kwargs):
            if path == folder:
                return self.project.resolve()
            return resolve(path, *args, **kwargs)

        with (patch.object(desktop_tools, 'DATA', self.root),
              patch.object(type(folder), 'resolve', redirected)):
            with self.assertRaisesRegex(ValueError, 'Unsafe Company regression directory'):
                desktop_tools.regression_folder()

    def test_graphical_company_profile_preflights_without_starting_play(self):
        binding = self.root / 'studio-inspection.json'
        binding.write_text(json.dumps(self.scope))
        with (patch.object(desktop_tools, 'official_studio_spec', return_value=dict(self.spec)),
              patch.object(desktop_tools, 'CONFIG', self.config),
              patch.object(desktop_tools, 'DATA', self.root)):
            report = desktop_tools.configure_regression('mobile', 'GAMEPLAY_PASSED')
            profile = json.loads(Path(report['path']).read_text())
            agent_playtest.validate_profile(profile, 'mobile')
            self.assertEqual(profile['regression']['expect_console'], ['GAMEPLAY_PASSED', 'DRZ_DEVICE mobile'])
            self.assertEqual(profile['studio_id'], 'fixture-instance')
            self.assertTrue(all(tool == 'get_studio_state' for tool, _ in self.calls()))
            approved = json.loads((self.root/'company-regressions/official-studio.json').read_text())
            self.assertNotIn('execute_luau', approved['mcpServers']['Roblox_Studio']['allowedTools'])
            desktop_tools.configure_regression('mobile')
            self.assertFalse(Path(report['path']).exists())
            with self.assertRaises(ValueError):
                desktop_tools.configure_regression('pc', 'DRZ_DEVICE pc')

    def test_playtest_checks_live_protocol_states_and_saves_evidence(self):
        profile = dict(self.scope, device='mobile', confirmed_test_copy=True, confirmed_device_mode=True,
                       scenario='Fixture navigation', max_actions=1, state={'path':['mode'],'edit':'edit','play':'play'},
                       start={'tool':'start_stop_play','arguments':{'mode':'start'}},
                       stop={'tool':'start_stop_play','arguments':{'mode':'stop'}},
                       capture={'tool':'screen_capture'}, console={'tool':'get_console_output'},
                       actions={'move':{'tool':'user_keyboard_input','arguments':{'key':'W'}}},
                       regression={'sequence':['move'],'expect_console':['FIXTURE_MOVED']})
        for key in ('capture', 'console'):
            profile[key]['arguments'] = {}
        profile_path = self.root / 'profile.json'
        profile_path.write_text(json.dumps(profile), encoding='utf-8')
        finish = []
        def task_api(endpoint, payload, **kwargs):
            if endpoint == 'playtests/begin':
                return {'id':12}
            if endpoint.endswith('/finish'):
                finish.append(json.loads(payload['report']))
                return {'status':'awaiting_approval'}
            return {}
        with patch.object(agent_playtest, 'local', side_effect=task_api):
            result = agent_playtest.run(self.config_file(), profile_path, 'mobile')
        self.assertEqual(result['tasks'], [12])
        self.assertTrue(finish[0]['play_state_confirmed'])
        self.assertTrue(finish[0]['edit_state_restored'])
        self.assertTrue(finish[0]['expected_console']['FIXTURE_MOVED'])
        self.assertEqual(self.calls()[0], ['get_studio_state', None])
        self.assertEqual(self.calls()[-2:], [['start_stop_play','stop'], ['get_studio_state',None]])
        self.assertTrue((self.root/'playtests'/'12'/'01.png').exists())

    def test_edit_checkpoints_and_refuses_stale_rollback(self):
        self.spec['companyEdits'] = dict(self.scope, confirmed_test_copy=True,
                                        paths=['game.Lighting', 'game.Workspace.NewFolder'])
        def set_light(value):
            return {'studio_edit':{'kind':'property','path':'game.Lighting',
                                   'class':'Lighting','property':'Brightness','value':value}}
        with Client(self.spec) as client:
            schemas = {tool['name']: tool['inputSchema'] for tool in client.tools()}
            def transact(payload):
                return studio_edits.transact(client,self.spec,schemas,payload,self.root)
            edit = transact(set_light(3))
            self.assertEqual((edit['before'], edit['observed']), (2,3))
            self.assertTrue((self.root/'studio-edits'/f"{edit['receipt']}.json").exists())
            transact(set_light(4))
            with self.assertRaisesRegex(RuntimeError, 'unconfirmed'):
                transact({'studio_rollback':edit['receipt']})
            folder = transact({'studio_edit':{'kind':'folder','path':'game.Workspace.NewFolder'}})
            rolled_back = transact({'studio_rollback':folder['receipt']})
            self.assertIs(rolled_back['observed'], False)
            with self.assertRaisesRegex(ValueError, 'outside the owner allowlist'):
                transact({'studio_edit':{'kind':'folder','path':'game.Workspace.OwnerAssets'}})


if __name__ == '__main__':
    unittest.main()
