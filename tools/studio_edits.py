"""Exact owner-approved, reversible Studio edits on an explicitly scoped place."""

import json
import math
import os
import pathlib
import re
import uuid

from mcp_bridge import state_data, studio_scope, targeted_call


# Numeric values are limited to stable scalar properties. Arbitrary Luau,
# scripts, identifiers represented as expressions, and user-owned deletes
# are outside this transaction protocol.
PROPERTIES = {
    'Lighting': {'Brightness': (0, 10), 'ClockTime': (0, 23.99),
                 'ExposureCompensation': (-5, 5), 'GlobalShadows': bool},
    'BasePart': {'Transparency': (0, 1), 'Reflectance': (0, 1),
                 'Anchored': bool, 'CanCollide': bool},
}
COMPONENT = re.compile(r'[A-Za-z_][A-Za-z0-9_]{0,79}')
LUA = r"""
local http = game:GetService("HttpService")
local p = http:JSONDecode(PAYLOAD)
local function unique(parent, name)
    local result
    for _, child in parent:GetChildren() do
        if child.Name == name then
            assert(result == nil, "Ambiguous path")
            result = child
        end
    end
    return result
end
local function observe()
    local parent = game
    for index = 1, #p.path - 1 do
        parent = assert(unique(parent, p.path[index]), "Parent changed")
    end
    local name = p.path[#p.path]
    local item = unique(parent, name)
    if p.kind == "property" then
        assert(item and item:IsA(p.class), "Instance class changed")
        return {value=item[p.property]}, item, parent, name
    end
    if item then
        assert(item.ClassName == "Folder" and #item:GetChildren() == 0,
               "Only empty managed folders can be changed")
        assert(item:GetAttribute("DRZCollectiveManagedFolder") == p.marker,
               "Folder is outside this receipt")
        for attribute, _ in item:GetAttributes() do
            assert(attribute == "DRZCollectiveManagedFolder", "Folder has other attributes")
        end
    end
    return {value=item ~= nil}, item, parent, name
end
local snapshot, item, parent, name = observe()
if p.write then
    assert(snapshot.value == p.expected, "Studio value changed before write")
    if p.kind == "property" then
        item[p.property] = p.value
    elseif p.value then
        local folder = Instance.new("Folder")
        folder.Name = name
        folder:SetAttribute("DRZCollectiveManagedFolder", p.marker)
        folder.Parent = parent
    else
        item:Destroy()
    end
end
local result = observe()
return http:JSONEncode(result)
"""


def validate_operation(operation, scope):
    if not isinstance(operation, dict) or operation.get('path') not in scope.get('paths', []):
        raise ValueError('Studio edit path is outside the owner allowlist')
    path = operation['path']
    if not isinstance(path, str) or len(path) > 500:
        raise ValueError('Invalid Studio edit path')
    elements = path.split('.')
    if len(elements) < 2 or elements[0] != 'game' or not all(map(COMPONENT.fullmatch, elements)):
        raise ValueError('Use an unambiguous game path')
    kind = operation.get('kind')
    if kind == 'folder' and set(operation) == {'kind', 'path'} and len(elements) >= 3:
        return {'kind': kind, 'path': elements[1:]}
    if kind != 'property' or set(operation) != {'kind','path','class','property','value'}:
        raise ValueError('Choose one scoped scalar property edit or managed folder creation')
    cls, key, value = operation['class'], operation['property'], operation['value']
    if not isinstance(cls, str) or not isinstance(key, str):
        raise ValueError('Invalid Studio property')
    rule = PROPERTIES.get(cls, {}).get(key)
    if rule is bool:
        valid = type(value) is bool
    else:
        valid = (rule is not None and type(value) in (int, float)
                 and rule[0] <= value <= rule[1])
    if not valid:
        raise ValueError('Property or value is outside the supported edit range')
    return dict(operation, path=elements[1:])


def observe(client, studio_id, schemas, operation, **change):
    payload = json.dumps(dict(operation, **change), allow_nan=False, separators=(',', ':'))
    # Decimal byte escapes produce one data-only Luau string with no interpolation.
    literal = '"' + ''.join(f'\\{byte:03d}' for byte in payload.encode()) + '"'
    code = LUA.replace('PAYLOAD', literal, 1)
    schema = schemas.get('execute_luau', {}).get('properties', {})
    modes = schema.get('datamodel_type', {}).get('enum', ['Edit'])
    edit = next((mode for mode in modes if isinstance(mode, str) and mode.lower() == 'edit'), None)
    if edit is None or 'code' not in schema:
        raise ValueError('Studio does not expose the supported Edit-mode Luau schema')
    call = {'tool':'execute_luau','arguments':{'code':code,'datamodel_type':edit}}
    data = state_data(client.call(*targeted_call(call, studio_id, {'execute_luau'}, schemas), timeout=10))
    value = data.get('value')
    if type(value) not in (bool, int, float) or (type(value) is float and not math.isfinite(value)):
        raise RuntimeError('Studio did not return the expected scalar edit evidence')
    return value


def transact(client, spec, schemas, payload, data):
    scope = spec.get('companyEdits', {})
    studio_id = studio_scope(scope)
    if scope.get('confirmed_test_copy') is not True or 'execute_luau' not in spec.get('allowedTools', []):
        raise ValueError('Studio edits require explicit permission on a disposable copy')
    if not isinstance(scope.get('paths'), list):
        raise ValueError('Configure exact Studio edit paths')
    root = pathlib.Path(data).resolve()
    folder = root / 'studio-edits'
    folder.mkdir(parents=True, exist_ok=True)
    if folder.resolve().parent != root or folder.is_symlink():
        raise ValueError('Unsafe Studio receipt folder')

    if set(payload) == {'studio_edit'}:
        operation = validate_operation(payload['studio_edit'], scope)
        identifier = uuid.uuid4().hex
        operation['marker'] = identifier
        original = observe(client, studio_id, schemas, operation)
        desired = operation.get('value', True)
        if original == desired and type(original) is type(desired):
            raise ValueError('Studio already has the requested value')
        receipt = {'studio_id':studio_id,'project':str(pathlib.Path(scope['project']).resolve()),
                   'operation':payload['studio_edit'],'original':original,'desired':desired}
        with (folder / f'{identifier}.json').open('x', encoding='utf-8') as stream:
            json.dump(receipt, stream)
            stream.flush()
            os.fsync(stream.fileno())
        action = 'applied'
    elif set(payload) == {'studio_rollback'}:
        identifier = payload['studio_rollback']
        if not isinstance(identifier, str) or not re.fullmatch('[0-9a-f]{32}', identifier):
            raise ValueError('Enter a valid Studio edit receipt')
        receipt_path = folder / f'{identifier}.json'
        if receipt_path.is_symlink():
            raise ValueError('Unsafe Studio edit receipt')
        receipt = json.loads(receipt_path.read_text(encoding='utf-8'))
        if receipt['studio_id'] != studio_id or receipt['project'] != str(pathlib.Path(scope['project']).resolve()):
            raise ValueError('Receipt belongs to another Studio instance or project')
        operation = validate_operation(receipt['operation'], scope)
        operation['marker'] = identifier
        original, desired = receipt['desired'], receipt['original']
        action = 'rolled_back'
    else:
        raise ValueError('Choose one Studio edit or rollback receipt')
    try:
        observe(client, studio_id, schemas, operation, write=True, expected=original, value=desired)
        observed = observe(client, studio_id, schemas, operation)
        if type(observed) is not type(desired) and not (
            type(observed) in (float, int) and type(desired) in (float, int)
        ) or observed != desired:
            raise RuntimeError('Studio did not confirm the requested value')
    except Exception as error:
        raise RuntimeError(f'Studio change unconfirmed. Inspect Studio before retrying. Receipt {identifier}.') from error
    return {'state':action,'receipt':identifier,'path':'.'.join(['game', *operation['path']]),
            'before':original,'observed':observed}
