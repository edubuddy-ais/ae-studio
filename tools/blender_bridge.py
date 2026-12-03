"""Run inside Blender background mode. Export real geometry and animation, not fake previews."""
import bpy, sys, pathlib, json
args=sys.argv[sys.argv.index('--')+1:]
if len(args) not in (2,3):raise ValueError('Usage: inspect|preview|glb|fbx output_path [generated_glb]')
mode,path=args[:2]; out=pathlib.Path(path).resolve()
if out.exists():raise FileExistsError(out)
if len(args) == 3:
    if mode != 'preview':raise ValueError('GLB import is preview-only')
    bpy.ops.object.select_all(action='SELECT')
    bpy.ops.object.delete(use_global=False)
    if 'FINISHED' not in bpy.ops.import_scene.gltf(filepath=args[2]):
        raise RuntimeError('GLB preview import failed')
if mode=='inspect':
    result={'objects':[{'name':o.name,'type':o.type,'vertices':len(o.data.vertices) if o.type=='MESH' else None,'polygons':len(o.data.polygons) if o.type=='MESH' else None} for o in bpy.context.scene.objects],'actions':[a.name for a in bpy.data.actions],'frame_range':[bpy.context.scene.frame_start,bpy.context.scene.frame_end]}
    result['rigs']=[{'armature':o.name,'bones':{b.name:b.parent.name if b.parent else None for b in o.data.bones},
                     'bound_meshes':[m.name for m in bpy.context.scene.objects if m.type=='MESH' and any(mod.type=='ARMATURE' and mod.object==o for mod in m.modifiers)]}
                    for o in bpy.context.scene.objects if o.type=='ARMATURE']
    out.write_text(json.dumps(result,indent=2),encoding='utf-8')
elif mode=='preview' and out.suffix.lower()=='.json':
    import array, base64
    textures = []
    texture_indices = {}

    def preview_texture(image):
        if not image or not image.packed_file:
            return None
        if image.name in texture_indices:
            return texture_indices[image.name]
        if len(textures) >= 4 or not all(0 < v <= 4096 for v in image.size):
            return None
        small = image.copy()
        try:
            width, height = small.size
            factor = min(1, 128 / max(width, height))
            w, h = max(1, round(width * factor)), max(1, round(height * factor))
            small.scale(w, h)
            pixels = array.array('f', [0]) * (w * h * 4)
            small.pixels.foreach_get(pixels)
            rgba = bytearray()
            for i, value in enumerate(pixels):
                value = max(0, min(1, value))
                if i % 4 != 3:
                    value = 12.92 * value if value <= 0.0031308 else 1.055 * value**(1/2.4) - 0.055
                rgba.append(round(value * 255))
            index = len(textures)
            textures.append({'width':w, 'height':h, 'rgba':base64.b64encode(rgba).decode('ascii')})
            texture_indices[image.name] = index
            return index
        finally:
            bpy.data.images.remove(small)

    deps=bpy.context.evaluated_depsgraph_get(); faces=[]; limit=3000
    objs=[o for o in bpy.context.scene.objects if o.type=='MESH'][:150]
    per=max(1,limit//max(1,len(objs)))
    for o in objs:
        ev=o.evaluated_get(deps);mesh=ev.to_mesh()
        try:
            mesh.calc_loop_triangles(); stride=max(1,(len(mesh.loop_triangles)+per-1)//per)
            for j in range(0,len(mesh.loop_triangles),stride):
                tri=mesh.loop_triangles[j]; mat=mesh.materials[tri.material_index] if tri.material_index<len(mesh.materials) else None
                color=list(mat.diffuse_color[:3]) if mat else [0.65,0.65,0.65]
                surface = {}
                if mat and mat.use_nodes and mat.node_tree:
                    node=next((n for n in mat.node_tree.nodes if n.type=='BSDF_PRINCIPLED'),None)
                    if node:
                        base = node.inputs['Base Color']
                        color = list(base.default_value[:3])
                        image_node = base.links[0].from_node if base.is_linked else None
                        uv = mesh.uv_layers.active
                        if image_node and image_node.type == 'TEX_IMAGE' and uv and not image_node.inputs['Vector'].is_linked:
                            texture = preview_texture(image_node.image)
                            if texture is not None:
                                surface = {'texture':texture, 'uv':[list(uv.data[k].uv) for k in tri.loops]}
                faces.append({'p':[list(ev.matrix_world@mesh.vertices[k].co) for k in tri.vertices],'c':color, **surface})
                if len(faces)>=limit:break
        finally:ev.to_mesh_clear()
        if len(faces)>=limit:break
    if not faces:raise RuntimeError('No mesh triangles in scene')
    lo=[min(p[k] for f in faces for p in f['p']) for k in range(3)];hi=[max(p[k] for f in faces for p in f['p']) for k in range(3)]
    center=[(a+b)/2 for a,b in zip(lo,hi)];scale=max(max(b-a for a,b in zip(lo,hi))/2,0.00001)
    for f in faces:f['p']=[[(p[k]-center[k])/scale for k in range(3)] for p in f['p']]
    out.write_text(json.dumps({'faces':faces, 'textures':textures} if textures else faces,allow_nan=False),encoding='utf-8')
elif mode=='glb' and out.suffix.lower()=='.glb':
    r=bpy.ops.export_scene.gltf(filepath=str(out),export_format='GLB',export_animations=True)
    if 'FINISHED' not in r:raise RuntimeError('glTF export failed')
elif mode=='fbx' and out.suffix.lower()=='.fbx':
    r=bpy.ops.export_scene.fbx(filepath=str(out),bake_anim=True,add_leaf_bones=False)
    if 'FINISHED' not in r:raise RuntimeError('FBX export failed')
else:raise ValueError('Invalid operation or extension')
if not out.is_file():raise RuntimeError('Expected output missing')
