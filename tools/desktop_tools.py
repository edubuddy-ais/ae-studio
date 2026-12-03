"""Explicit owner-run native desktop tool dispatch; no shell or model-chosen paths."""
import json, os, pathlib, re, subprocess, sys, tempfile
from mcp_bridge import Client, SECRET_NAMES, TRANSPORT_ERRORS, state_data, studio_scope, targeted_call, validate_approved_call
from agent_playtest import company_regression, prepare_session, require_state, validate_profile, run as playtest
ROOT=pathlib.Path(__file__).resolve().parents[1]
CONFIG=pathlib.Path(os.environ.get('AE_MCP_CONFIG',ROOT/'config'/'mcp.json'))
DATA=pathlib.Path(os.environ.get('NEXUS_DATA','data')).resolve()
SAFE_ENV={k:v for k,v in os.environ.items() if k.upper() not in SECRET_NAMES|{'AE_LOCAL_API_KEY','ROBLOX_API_KEY'}}

def embedded_preview_materials(document, binary):
    import struct
    buffers = document.get('buffers', [])
    if len(buffers) != 1 or 'uri' in buffers[0] or document.get('extensionsUsed') or document.get('extensionsRequired'):
        raise ValueError('Preview requires self-contained GLB geometry')
    images = document.get('images', [])
    if len(images) > 4:
        raise ValueError('Preview supports up to four embedded textures')
    views = document.get('bufferViews', [])
    for image in images:
        index = image.get('bufferView')
        if 'uri' in image or image.get('mimeType') != 'image/png' or type(index) is not int or not 0 <= index < len(views):
            raise ValueError('Preview supports embedded PNG textures only')
        view = views[index]
        offset, size = view.get('byteOffset', 0), view.get('byteLength')
        if (view.get('buffer') != 0 or type(offset) is not int or type(size) is not int
            or offset < 0 or not 33 <= size <= 4*1024*1024 or offset + size > len(binary)):
            raise ValueError('Invalid GLB texture buffer')
        header = binary[offset:offset+24]
        if header[:16] != b'\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR' or not all(0 < n <= 1024 for n in struct.unpack('>II',header[16:24])):
            raise ValueError('Embedded PNG dimensions exceed the preview limit')

def blender(scene,mode, expected=None, *, timeout=180):
    if mode not in ('inspect','preview','glb','fbx','generate'):raise ValueError('Unsupported Blender mode')
    src=pathlib.Path(scene).resolve(strict=True)
    generated = mode == 'preview' and src.suffix.lower() == '.glb'
    if generated:
        import hashlib
        import struct
        if src.parent != DATA / 'generated-models' or not expected:
            raise ValueError('Preview requires a generated model and its recorded digest')
        with src.open('rb') as source:
            data = source.read(8 * 1024 * 1024 + 1)
        if len(data) > 8 * 1024 * 1024 or hashlib.sha256(data).hexdigest() != expected:
            raise ValueError('The generated model no longer matches its receipt')
        magic, version, length, json_size, tag = struct.unpack_from('<4sIII4s', data)
        if magic != b'glTF' or version != 2 or length != len(data) or tag != b'JSON' or json_size > length - 20:
            raise ValueError('Invalid generated GLB header')
        document = json.loads(data[20:20 + json_size])
        start = 20 + json_size
        if start + 8 > length:
            raise ValueError('Missing GLB binary buffer')
        size, kind = struct.unpack_from('<I4s', data, start)
        if kind != b'BIN\x00' or size != length - start - 8:
            raise ValueError('Invalid GLB binary buffer')
        embedded_preview_materials(document, memoryview(data)[start+8:])
    elif src.suffix.lower()!=('.json' if mode=='generate' else '.blend'):
        raise ValueError('Expected trusted scene or model specification')
    DATA.mkdir(parents=True,exist_ok=True)
    if mode=='preview':out=DATA/'desktop-preview.json';out.unlink(missing_ok=True)
    else:
        folder=DATA/'exports';folder.mkdir(exist_ok=True)
        import uuid
        out=folder/f'{src.stem}-{uuid.uuid4().hex[:10]}.{ {"inspect":"json","generate":"blend"}.get(mode,mode)}'
    exe=os.environ.get('AE_BLENDER_EXE')
    if not exe:
        import shutil
        exe=shutil.which('blender') or shutil.which('blender.exe')
    if not exe:
        choices=sorted((pathlib.Path(os.environ.get('ProgramFiles','C:/Program Files'))/'Blender Foundation').glob('Blender*/blender.exe'),reverse=True);exe=str(choices[0]) if choices else None
    if not exe:raise ValueError('Set AE_BLENDER_EXE to your Blender executable')
    args=[exe,'--background','--disable-autoexec']
    if mode=='generate':args+=['--factory-startup','--python-exit-code','1','--python',str(ROOT/'tools'/'blender_generate.py'),'--',str(src),str(out)]
    elif generated:
        import tempfile
        # Import the verified bytes, even if the original is changed after review.
        with tempfile.TemporaryDirectory(prefix='drz-preview-', dir=DATA) as folder:
            snapshot = pathlib.Path(folder) / 'asset.glb'
            snapshot.write_bytes(data)
            args += ['--factory-startup','--python-exit-code','1','--python',str(ROOT/'tools'/'blender_bridge.py'),
                     '--',mode,str(out),str(snapshot)]
            subprocess.run(args,env=SAFE_ENV,check=True,timeout=timeout,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        if not out.is_file():raise RuntimeError('Blender did not create requested output')
        return {'path':str(out),'mode':mode}
    else:args +=[str(src),'--python-exit-code','1','--python',str(ROOT/'tools'/'blender_bridge.py'),'--',mode,str(out)]
    subprocess.run(args,env=SAFE_ENV,check=True,timeout=timeout,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    if not out.is_file():raise RuntimeError('Blender did not create requested output')
    return {'path':str(out),'mode':mode}

def company_model(recipe):
    import shutil
    folder = DATA / "generated-models"
    folder.mkdir(exist_ok=True)
    if folder.is_symlink() or folder.resolve().parent != DATA:
        raise ValueError("Unsafe output folder")
    scene = pathlib.Path(blender(recipe, "generate", timeout=40)["path"])
    try:
        exported = pathlib.Path(blender(scene, "glb", timeout=40)["path"])
        result = folder / exported.name.lstrip(".")
        if result.exists():
            raise FileExistsError(result)
        shutil.move(exported, result)
    finally:
        scene.unlink(missing_ok=True)
    return {"source": f"model/{result.name}"}

def company_reads(spec, discovered, allowed):
    """Use only read calls explicitly configured for this workspace and discovered today."""
    approved = spec.get('companyInspection', {})
    if not approved:
        return []
    project = os.environ.get('NEXUS_PROJECT')
    scope = approved.get('project')
    if not project or not isinstance(scope, str) or not pathlib.Path(scope).is_absolute():
        return []
    if pathlib.Path(project).resolve() != pathlib.Path(scope).resolve():
        return []
    target = studio_scope(approved) if 'studio_id' in approved else None
    if target and approved.get('select'):
        raise ValueError('Use a Studio ID without a legacy selection call')
    reads = []
    read_tools = {'inspect_instance', 'search_game_tree', 'script_read', 'get_console_output'}
    for call in approved.get('reads', [])[:3]:
        if target:
            if call.get('tool') not in discovered:
                continue
            name, args = targeted_call(call, target, allowed & read_tools, discovered)
            if len(json.dumps(args)) > 1500:
                raise ValueError('Studio inspection arguments exceed their size limit')
            reads.append((name, args))
            continue
        try:
            name, args = validate_approved_call(call, allowed & read_tools, discovered)
        except ValueError:
            continue
        if len(json.dumps(args)) <= 1500:
            reads.append((name, args))
    return reads

def inspect_connection(client, spec):
    discovered = {tool['name']:tool.get('inputSchema',{}) for tool in client.tools(timeout=2.5)}
    allowed = set(spec.get('allowedTools', []))
    config = spec.get('companyInspection', {})
    target = studio_scope(config) if 'studio_id' in config else None
    calls = []
    for name in ('list_roblox_studios', 'get_studio_state'):
        if name not in allowed or name not in discovered:
            continue
        if name == 'get_studio_state' and target is None and 'studio_id' in discovered[name].get('properties', {}):
            continue
        try:
            calls.append(targeted_call({'tool':name}, target, allowed, discovered))
        except ValueError:
            if target:
                raise
    reads = company_reads(spec, discovered, allowed)
    selector = config.get('select')
    if reads and selector is not None:
        name, args = validate_approved_call(selector, allowed & {'set_active_studio'}, discovered)
        if not args:
            raise ValueError('Select an explicit Studio instance for project inspection')
        client.request('tools/call', {'name':name, 'arguments':args}, timeout=2.5)
    observed = []
    studios = []
    for name, args in calls + reads:
        result = client.request('tools/call', {'name':name,'arguments':args}, timeout=2.5)
        if name == 'list_roblox_studios':
            studios = studio_choices(result)
        text = [item['text'] for item in result.get('content', []) if isinstance(item, dict)
                and item.get('type') == 'text' and isinstance(item.get('text'), str)]
        if isinstance(result.get('structuredContent'), dict):
            text.append(json.dumps(result['structuredContent'], ensure_ascii=False))
        evidence = '\n'.join(text).strip()
        if evidence:
            observed.append({'tool':name,'text':evidence[:1100]})
    if not observed:
        raise ValueError('No allowlisted Roblox Studio status tool with a compatible schema returned textual evidence')
    return {'studio_status':observed, 'studios':studios}

def official_studio_spec():
    if os.name != 'nt' or not os.environ.get('LOCALAPPDATA') or not os.environ.get('SystemRoot'):
        raise FileNotFoundError('Official Windows Studio launcher unavailable')
    batch = pathlib.Path(os.environ['LOCALAPPDATA']) / 'Roblox' / 'mcp.bat'
    cmd = pathlib.Path(os.environ['SystemRoot']) / 'System32' / 'cmd.exe'
    if not all(path.is_absolute() and path.is_file() for path in (batch, cmd)):
        raise FileNotFoundError('Enable MCP in Roblox Studio first')
    if any(char in str(batch) for char in '"%&|!^<>\r\n'):
        raise ValueError('Studio launcher path contains unsupported command characters')
    return {'command': str(cmd), 'args': ['/d', '/v:off', '/c', str(batch)],
            'allowedTools': ['list_roblox_studios']}

def studio_choices(result):
    value = result.get('structuredContent')
    if value is None:
        items = result.get('content', [])
        if len(items) != 1 or items[0].get('type') != 'text':
            return []
        try:
            value = json.loads(items[0]['text'])
        except (ValueError, KeyError, TypeError):
            return []
    if isinstance(value, dict):
        value = value.get('studios', value.get('instances'))
    if not isinstance(value, list):
        return []
    studios = {}
    for row in value[:100]:
        if not isinstance(row, dict):
            continue
        identifier = row.get('studio_id', row.get('id'))
        if not isinstance(identifier, str) or not re.fullmatch(r'[A-Za-z0-9_{}.-]{1,160}', identifier):
            continue
        if identifier in studios:
            raise ValueError('Studio returned duplicate instance IDs')
        studios[identifier] = {'studio_id': identifier, 'name': str(row.get('name') or identifier)[:160],
                               'place_id': str(row.get('place_id') or '')[:40]}
    return list(studios.values())

def discovery_spec(mode, server):
    try:
        with CONFIG.open(encoding='utf-8-sig') as source:
            return json.load(source)['mcpServers'][server], False
    except FileNotFoundError:
        if server != 'Roblox_Studio' or mode not in ('mcp-list', 'mcp-status', 'studio-select', 'studio-sessions'):
            raise
    spec = official_studio_spec()
    binding = DATA / 'studio-inspection.json'
    if binding.is_file() and mode == 'mcp-status':
        with binding.open(encoding='utf-8') as source:
            selected = json.loads(source.read(8193))
        target = studio_scope(selected)
        spec['allowedTools'] = ['get_studio_state', 'get_console_output']
        spec['companyInspection'] = {'project': selected['project'], 'studio_id': target,
                                     'reads': [{'tool': 'get_console_output'}]}
    return spec, True

def bind_studio(client, spec, identifier):
    # A selection is valid only for an instance returned by a fresh read.
    schemas = {t['name']:t.get('inputSchema', {}) for t in client.tools(timeout=3)}
    name, args = targeted_call({'tool':'list_roblox_studios'}, None, set(spec['allowedTools']), schemas)
    rows = studio_choices(client.request('tools/call', {'name':name, 'arguments':args}, timeout=3))
    if not any(row['studio_id'] == identifier for row in rows):
        raise ValueError('The selected Studio is no longer available')
    project = pathlib.Path(os.environ['NEXUS_PROJECT']).resolve(strict=True)
    selected = {'project':str(project), 'studio_id':identifier}
    studio_scope(selected)
    DATA.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=DATA, mode='w', encoding='utf-8', delete=False) as tmp:
        snapshot = pathlib.Path(tmp.name)
        json.dump(selected, tmp)
    try:
        snapshot.replace(DATA / 'studio-inspection.json')
    finally:
        snapshot.unlink(missing_ok=True)
    return {'selected_studio': identifier, 'project':str(project)}

def regression_folder():
    # Windows can expand short path components while resolving the directory.
    # Compare the child against the canonical workspace root.
    folder = DATA.resolve(strict=True) / 'company-regressions'
    folder.mkdir(parents=True, exist_ok=True)
    if folder.resolve(strict=True) != folder:
        raise ValueError('Unsafe Company regression directory')
    return folder

def save_snapshot(path, payload):
    with tempfile.NamedTemporaryFile(dir=path.parent, mode='w', encoding='utf-8', delete=False) as file:
        snapshot = pathlib.Path(file.name)
        json.dump(payload, file, sort_keys=True)
    try:
        snapshot.replace(path)
    finally:
        snapshot.unlink(missing_ok=True)

def configure_regression(device, marker=None):
    if device not in ('pc', 'mobile'):
        raise ValueError('Select PC or mobile')
    if os.environ.get('AE_COMPANY_' + device.upper() + '_REGRESSION'):
        raise ValueError('The launcher supplies the active profile for this device')
    folder = regression_folder()
    profile_path = folder / (device + '.json')
    if marker is None:
        profile_path.unlink(missing_ok=True)
        return {'profile_status':f'Company {device} testing disabled for this project'}
    if not re.fullmatch(r'[A-Za-z0-9_-][A-Za-z0-9 .:_-]{0,99}', marker) or marker.startswith('DRZ_DEVICE'):
        raise ValueError('Enter a distinct single-line gameplay assertion')
    if CONFIG.exists():
        raise ValueError('Use the approved profile for this owner-configured MCP server')
    with (DATA / 'studio-inspection.json').open(encoding='utf-8') as file:
        binding = json.loads(file.read(8193))
    identifier = studio_scope(binding)
    spec = official_studio_spec()
    spec['allowedTools'] = ['get_studio_state', 'start_stop_play', 'get_console_output', 'screen_capture', 'script_read']
    with Client(spec, initialize_timeout=5) as client:
        schemas = {t['name']:t.get('inputSchema') for t in client.tools(timeout=4)}
        name, args = targeted_call({'tool':'get_studio_state'}, identifier, set(spec['allowedTools']), schemas)
        current = state_data(client.call(name, args, timeout=4))
        mapping = []
        for field, value in current.items():
            if field.lower() in ('mode', 'state', 'play_state', 'studiomode') and value in ('Edit', 'edit'):
                mapping.append({'path':[field], 'edit':value, 'play':'Play' if value == 'Edit' else 'play'})
            elif field.lower() in ('is_playing', 'isplaying') and value is False:
                mapping.append({'path':[field], 'edit':False, 'play':True})
        if len(mapping) != 1:
            raise ValueError('Studio must expose one supported Edit mode field. Use a custom profile for other schemas.')
        profile = dict(project=binding['project'], studio_id=identifier, device=device, state=mapping[0],
                       confirmed_test_copy=True, confirmed_device_mode=True, max_actions=1,
                       scenario='Check the approved gameplay and device assertions in Studio.',
                       actions={}, regression={'sequence':[], 'expect_console':[marker, 'DRZ_DEVICE ' + device]})
        validate_profile(profile, device)
        bound = prepare_session(client, profile, spec)
        require_state(client, bound, 'edit')
    save_snapshot(folder / 'official-studio.json', {'mcpServers':{'Roblox_Studio':spec}})
    save_snapshot(profile_path, profile)
    return {'profile_status':f'Saved Company {device} regression for {identifier}', 'path':str(profile_path)}

def mcp(mode, server, filename=None):
    spec, automatic = discovery_spec(mode, server)
    if mode == 'studio-select':
        if not automatic:
            raise ValueError('The owner configuration controls this Studio selection')
        with Client(spec, initialize_timeout=3) as client:
            return bind_studio(client, spec, filename)
    if mode in ('mcp-status', 'studio-sessions'):
        if mode == 'studio-sessions':
            spec = dict(spec, allowedTools=['list_roblox_studios'], companyInspection={})
        # Only status/read calls may be replayed after a transport failure.
        for attempt in range(2):
            try:
                with Client(spec, initialize_timeout=2.5) as client:
                    report = inspect_connection(client, spec)
                    report['selectable'] = automatic
                    report['selected_studio'] = spec.get('companyInspection', {}).get('studio_id')
                    return report
            except TRANSPORT_ERRORS:
                if attempt:
                    raise
    with Client(spec) as client:
        if mode == 'mcp-list':
            return client.tools()
        payload = json.loads(pathlib.Path(filename).read_text(encoding='utf-8-sig'))
        schemas = {tool['name']:tool.get('inputSchema') for tool in client.tools()}
        if isinstance(payload, dict) and {'studio_edit', 'studio_rollback'} & payload.keys():
            from studio_edits import transact
            return transact(client, spec, schemas, payload, DATA)
        if spec.get('companyEdits') and isinstance(payload, dict) and payload.get('tool') == 'execute_luau':
            raise ValueError('This Studio connection requires a scoped edit or rollback receipt')
        return client.call(*validate_approved_call(payload, set(spec.get('allowedTools', [])), schemas))

def main():
    mode,*args=sys.argv[1:]
    if mode=='blender':result=blender(*args)
    elif mode=='company-model':result=company_model(*args)
    elif mode=='mcp-status':result=studio_probe(*args)
    elif mode in ('mcp-list','mcp-call','studio-select','studio-sessions'):result=mcp(mode,*args)
    elif mode=='playtest':result=playtest(CONFIG,*args)
    elif mode=='configure-regression':result=configure_regression(*args)
    elif mode=='company-regression':result=company_regression(CONFIG,*args)
    elif mode=='upload':
        from roblox_upload import upload_spec
        result=upload_spec(*args)
    elif mode=='vfx':
        from vfx_texture import generate
        result=generate(*args)
    else:raise ValueError('Unsupported desktop action')
    print(json.dumps(result,ensure_ascii=False,indent=2))

def studio_probe(server):
    # Keep paths, arguments and server output out of connection errors.
    try:
        return mcp('mcp-status', server)
    except FileNotFoundError:
        return {'blocked': 'The Studio MCP configuration or its executable could not be found'}
    except KeyError:
        return {'blocked': 'The selected Studio MCP server is missing or incomplete in the configuration'}
    except (TimeoutError, EOFError, BrokenPipeError):
        return {'blocked': 'The configured Studio MCP server closed or timed out'}
    except (ValueError, TypeError, AttributeError):
        return {'blocked': 'The Studio MCP configuration or discovered tool schema could not provide approved reads'}
    except (RuntimeError, OSError):
        return {'blocked': 'The configured Studio MCP server failed to start or rejected the inspection'}

if __name__=='__main__':main()
