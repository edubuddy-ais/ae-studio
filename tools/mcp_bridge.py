"""Owner-operated stdio MCP bridge. No shell or remote credentials from agents."""
import argparse, json, os, pathlib, queue, re, subprocess, threading, time

SECRET_NAMES = {
    'GROQ_API_KEY', 'GEMINI_API_KEY', 'FREELLMAPI_API_KEY', 'OPENAI_API_KEY',
    'ANTHROPIC_API_KEY', 'OPENROUTER_API_KEY', 'AE_LOCAL_API_KEY', 'ROBLOX_API_KEY',
    'GH_TOKEN', 'GITHUB_TOKEN', 'CLAUDE_CODE_OAUTH_TOKEN', 'CODEX_API_KEY',
}
ENV_REFERENCE = re.compile(r'\$(?:\{([A-Za-z_][A-Za-z0-9_]*)\}|([A-Za-z_][A-Za-z0-9_]*))|%([A-Za-z_][A-Za-z0-9_]*)%')

def expand_path(value, environment):
    def substitute(match):
        name = next(part for part in match.groups() if part)
        if name.upper() in SECRET_NAMES:
            raise ValueError('MCP command and arguments must not reference application credentials')
        return environment.get(name, match[0])
    return ENV_REFERENCE.sub(substitute, value)

TRANSPORT_ERRORS = (TimeoutError, EOFError, BrokenPipeError, ConnectionError)

def studio_scope(config):
    """Bind modern calls to the owner-selected Studio and the active project."""
    project = os.environ.get('NEXUS_PROJECT')
    scope = config.get('project')
    studio_id = config.get('studio_id')
    if (not project or not isinstance(scope, str) or not pathlib.Path(scope).is_absolute()
        or pathlib.Path(scope).resolve(strict=True) != pathlib.Path(project).resolve(strict=True)):
        raise ValueError('Studio scope does not match the active project')
    if (not isinstance(studio_id, str) or not 1 <= len(studio_id) <= 160
        or any(not ch.isprintable() or ch.isspace() for ch in studio_id)):
        raise ValueError('Set the exact Studio ID reported by list_roblox_studios')
    return studio_id

def targeted_call(call, studio_id, allowed, schemas):
    """The owner binding wins. A tool payload cannot switch Studio instances."""
    if not isinstance(call, dict) or not isinstance(call.get('arguments', {}), dict):
        raise ValueError('Invalid Studio tool call')
    name = call.get('tool')
    args = dict(call.get('arguments', {}))
    if studio_id is not None and name != 'list_roblox_studios':
        schema = schemas.get(name, {})
        if 'studio_id' not in schema.get('properties', {}):
            raise ValueError(f'{name} cannot target an explicit Studio instance')
        if args.get('studio_id', studio_id) != studio_id:
            raise ValueError('Call targets a different Studio instance')
        args['studio_id'] = studio_id
    return validate_approved_call(dict(call, arguments=args), allowed, schemas)

def state_data(result):
    """Accept exactly one JSON state payload, including text-wrapped MCP replies."""
    if not isinstance(result, dict):
        raise ValueError('Studio returned no state object')
    if isinstance(result.get('structuredContent'), dict):
        return result['structuredContent']
    content = result.get('content', [])
    if isinstance(content, list) and len(content) == 1 and isinstance(content[0], dict):
        text = content[0].get('text')
        if content[0].get('type') == 'text' and isinstance(text, str):
            data = json.loads(text)
            if isinstance(data, dict):
                return data
    raise ValueError('Studio returned no structured state evidence')

PLAY_TOOLS = {'list_roblox_studios','get_studio_state','start_stop_play','get_console_output','screen_capture','character_navigation','user_keyboard_input','user_mouse_input','inspect_instance','search_game_tree','script_read'}
def validate_call_arguments(schema, args, tool):
    """Check required fields, declared argument types and enum values before a call."""
    if not isinstance(schema, dict) or schema.get('type') != 'object' or not isinstance(args, dict):
        raise ValueError(f'{tool} must expose an object input schema')
    props = schema.get('properties', {})
    if any(field not in args for field in schema.get('required', [])):
        raise ValueError(f'{tool} is missing an argument required by Studio')
    value_types = {
        'boolean': (bool,), 'integer': (int,), 'number': (int, float),
        'string': (str,), 'object': (dict,), 'array': (list,), 'null': (type(None),),
    }
    for field, value in args.items():
        if field not in props and schema.get('additionalProperties') is not True:
            raise ValueError(f'{tool} has an argument absent from the Studio schema: {field}')
        prop = props.get(field, {})
        accepted = prop.get('type')
        types = accepted if isinstance(accepted, list) else [accepted]
        if accepted is not None and not any(type(value) in value_types.get(kind, ()) for kind in types):
            raise ValueError(f'{tool} argument type changed: {field}')
        if 'enum' in prop and value not in prop['enum']:
            raise ValueError(f'{tool} argument is outside the supported values: {field}')

class Client:
    def __init__(self, spec, initialize_timeout=90):
        self.initialize_timeout = initialize_timeout
        command=spec['command']; args=spec.get('args',[])
        if not isinstance(command,str) or not isinstance(args,list) or not all(isinstance(a,str) for a in args): raise ValueError('Invalid owner configuration')
        environment = {k:v for k,v in os.environ.items() if k.upper() not in SECRET_NAMES}
        argv = [expand_path(part, environment) for part in [command, *args]]
        self.p=subprocess.Popen(argv,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,env=environment,text=True,encoding='utf-8',bufsize=1)
        self.q=queue.Queue(maxsize=16); self.id=0
        self.closed = threading.Event()
        def publish(message):
            while not self.closed.is_set():
                try:
                    self.q.put(message, timeout=0.1)
                    return
                except queue.Full:
                    continue
        def pump():
            try:
                while not self.closed.is_set():
                    line=self.p.stdout.readline(16*1024*1024+1)
                    if not line:break
                    if len(line)>16*1024*1024 or not line.endswith('\n'):raise ValueError('Oversized MCP message')
                    message = json.loads(line)
                    if not isinstance(message, dict):
                        raise ValueError('Invalid MCP message')
                    publish(message)
            except Exception as e:publish(e)
            finally:
                self.p.stdout.close()
                publish(EOFError('MCP server closed'))
        self.reader = threading.Thread(target=pump,daemon=True)
        self.reader.start()
    def send(self,method,params=None,id=None):
        obj={'jsonrpc':'2.0','method':method}
        if params is not None:obj['params']=params
        if id is not None:obj['id']=id
        self.p.stdin.write(json.dumps(obj)+'\n');self.p.stdin.flush()
    def request(self,method,params=None,timeout=90):
        self.id+=1; id=self.id; self.send(method,params,id); end=time.monotonic()+timeout
        while True:
            remain=end-time.monotonic()
            if remain<=0:raise TimeoutError(method)
            try:m=self.q.get(timeout=remain)
            except queue.Empty:raise TimeoutError(method)
            if isinstance(m,Exception):raise m
            if m.get('id')==id and 'method' not in m:
                if 'error' in m:raise RuntimeError(f'MCP {method} failed: {m["error"].get("code")}')
                result=m['result']
                if isinstance(result,dict) and result.get('isError'):raise RuntimeError(f'Tool reported failure: {method}')
                return result
            if 'method' in m and 'id' in m:
                reply={'jsonrpc':'2.0','id':m['id'],'error':{'code':-32601,'message':'Client capability not supported'}}
                self.p.stdin.write(json.dumps(reply)+'\n'); self.p.stdin.flush()
    def __enter__(self):
        try:
            r=self.request('initialize',{'protocolVersion':'2025-06-18','capabilities':{},'clientInfo':{'name':'Ae Studio','version':'0.4.0'}},timeout=self.initialize_timeout)
            if r.get('protocolVersion') not in ('2024-11-05','2025-03-26','2025-06-18','2025-11-25'):raise RuntimeError('Unsupported negotiated protocol')
            self.send('notifications/initialized');return self
        except BaseException:
            self.close();raise
    def close(self):
        if self.closed.is_set():
            return
        self.closed.set()
        try:self.p.stdin.close()
        except BrokenPipeError:pass
        try:self.p.wait(timeout=3)
        except subprocess.TimeoutExpired:self.p.kill();self.p.wait()
        self.reader.join(timeout=1)
    def __exit__(self,*exc):self.close()
    def tools(self, timeout=90):
        out=[];cursor=None
        for _ in range(20):
            r=self.request('tools/list',{'cursor':cursor} if cursor else {},timeout=timeout)
            out.extend(r.get('tools',[]));cursor=r.get('nextCursor')
            if not cursor:return out
        raise RuntimeError('Too many tool pages')
    def call(self,name,args,timeout=90):return self.request('tools/call',{'name':name,'arguments':args},timeout=timeout)

def run_scenario(c,steps,allowed):
    if not 1<=len(steps)<=30:raise ValueError('1–30 steps required')
    schemas = {tool['name']: tool.get('inputSchema') for tool in c.tools()}
    # Validate the whole batch before any steps can affect a live session.
    approved = [validate_approved_call(step, allowed, schemas) for step in steps]
    return [{'tool': name, 'result': c.call(name, args)} for name, args in approved]

def validate_approved_call(payload, allowed, schemas):
    if not isinstance(payload, dict) or set(payload) - {'tool', 'arguments'}:
        raise ValueError('Expected one tool name and its arguments')
    name = payload.get('tool')
    if not isinstance(name, str) or name not in allowed or name not in schemas:
        raise ValueError('Tool is not allowlisted and available on this server')
    args = payload.get('arguments', {})
    validate_call_arguments(schemas[name], args, name)
    return name, args

def main():
    p=argparse.ArgumentParser();p.add_argument('config');p.add_argument('server');p.add_argument('action',choices=['list','scenario','call']);p.add_argument('--input');p.add_argument('--output');p.add_argument('--approve',action='store_true');a=p.parse_args()
    spec=json.loads(pathlib.Path(a.config).read_text(encoding='utf-8'))['mcpServers'][a.server]
    if a.action!='list' and not a.approve:p.error('Owner must pass --approve for actual tool execution')
    with Client(spec) as c:
        if a.action=='list':result=c.tools()
        else:
            payload=json.loads(pathlib.Path(a.input).read_text(encoding='utf-8'));allowed=set(spec.get('allowedTools',[]))
            if a.action=='scenario':result=run_scenario(c,payload,allowed & PLAY_TOOLS)
            else:
                schemas = {tool['name']: tool.get('inputSchema') for tool in c.tools()}
                result = c.call(*validate_approved_call(payload, allowed, schemas))
    data=json.dumps(result,ensure_ascii=False,indent=2)
    if a.output:
        with open(a.output,'x',encoding='utf-8') as f:f.write(data)
    else:print(data)
if __name__=='__main__':main()
