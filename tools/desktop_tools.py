"""Explicit owner-run native desktop tool dispatch; no shell or model-chosen paths."""
import json, os, pathlib, subprocess, sys, tempfile
from mcp_bridge import Client, SECRET_NAMES, TRANSPORT_ERRORS, studio_scope, targeted_call, validate_approved_call
from agent_playtest import company_regression, run as playtest
ROOT=pathlib.Path(__file__).resolve().parents[1]
CONFIG=pathlib.Path(os.environ.get('AE_MCP_CONFIG',ROOT/'config'/'mcp.json'))
DATA=pathlib.Path(os.environ.get('NEXUS_DATA','data')).resolve()
SAFE_ENV={k:v for k,v in os.environ.items() if k.upper() not in SECRET_NAMES|{'AE_LOCAL_API_KEY','ROBLOX_API_KEY'}}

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
        if document.get('images') or document.get('extensionsUsed') or any(
            'uri' in buffer for buffer in document.get('buffers', [])
        ):
            raise ValueError('Preview is limited to embedded, untextured geometry')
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
    for name, args in calls + reads:
        result = client.request('tools/call', {'name':name,'arguments':args}, timeout=2.5)
        text = [item['text'] for item in result.get('content', []) if isinstance(item, dict)
                and item.get('type') == 'text' and isinstance(item.get('text'), str)]
        if isinstance(result.get('structuredContent'), dict):
            text.append(json.dumps(result['structuredContent'], ensure_ascii=False))
        evidence = '\n'.join(text).strip()
        if evidence:
            observed.append({'tool':name,'text':evidence[:1100]})
    if not observed:
        raise ValueError('No allowlisted Roblox Studio status tool with a compatible schema returned textual evidence')
    return {'studio_status':observed}

def mcp(mode, server, filename=None):
    spec = json.loads(CONFIG.read_text(encoding='utf-8-sig'))['mcpServers'][server]
    if mode == 'mcp-status':
        # Only status/read calls may be replayed after a transport failure.
        for attempt in range(2):
            try:
                with Client(spec, initialize_timeout=2.5) as client:
                    return inspect_connection(client, spec)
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
    elif mode in ('mcp-list','mcp-call'):result=mcp(mode,*args)
    elif mode=='playtest':result=playtest(CONFIG,*args)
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
