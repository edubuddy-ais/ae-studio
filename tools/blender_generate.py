"""Run inside Blender. Declarative primitives, materials and object keyframes only.
Never execute model-generated Python or eval arbitrary strings.
"""
import bpy,json,math,pathlib,sys
src,dst=map(pathlib.Path,sys.argv[sys.argv.index('--')+1:]);spec=json.loads(src.read_text(encoding='utf-8-sig'))
if dst.exists():raise FileExistsError(dst)
def vec(v,n,limit=1000):
    if not isinstance(v,list) or len(v)!=n or any(type(x) not in (float,int) or not math.isfinite(x) or abs(x)>limit for x in v):raise ValueError('Invalid vector')
    return v
items=spec.get('objects',[])
if not 1<=len(items)<=128:raise ValueError('1–128 primitives allowed')
bpy.ops.object.select_all(action='SELECT');bpy.ops.object.delete(use_global=False)
scene=bpy.context.scene;scene.render.fps=30;scene.frame_start=1;scene.frame_end=120
for x in items:
    typ=x['kind'];name=x['name'];loc=vec(x.get('location',[0,0,0]),3);rot=vec(x.get('rotation_degrees',[0,0,0]),3);scale=vec(x.get('scale',[1,1,1]),3);color=vec(x.get('color',[0.6,0.6,0.6]),3,1)
    if not isinstance(name,str) or not 1<=len(name)<=80 or any(a<=0 for a in scale) or any(a<0 for a in color):raise ValueError('Invalid object')
    if typ=='cube':bpy.ops.mesh.primitive_cube_add(size=2,location=loc)
    elif typ=='sphere':bpy.ops.mesh.primitive_uv_sphere_add(segments=16,ring_count=8,location=loc)
    elif typ=='cylinder':bpy.ops.mesh.primitive_cylinder_add(vertices=16,location=loc)
    elif typ=='cone':bpy.ops.mesh.primitive_cone_add(vertices=16,location=loc)
    else:raise ValueError('Unknown primitive')
    o=bpy.context.object;o.name=name;o.scale=scale;o.rotation_euler=[math.radians(a) for a in rot]
    mat=bpy.data.materials.new(name+' Material');mat.diffuse_color=(*color,1);mat.use_nodes=True;mat.node_tree.nodes.get('Principled BSDF').inputs['Base Color'].default_value=(*color,1);o.data.materials.append(mat)
    keys=x.get('keyframes',[])
    if len(keys)>32:raise ValueError('Too many keyframes')
    for k in keys:
        f=k['frame'];
        if type(f)!=int or not 1<=f<=120:raise ValueError('Frame outside range')
        for field,prop in [('location','location'),('rotation_degrees','rotation_euler'),('scale','scale')]:
            if field in k:
                v=vec(k[field],3);setattr(o,prop,[math.radians(a) for a in v] if field=='rotation_degrees' else v);o.keyframe_insert(data_path=prop,frame=f)
scene.frame_set(1);bpy.ops.wm.save_as_mainfile(filepath=str(dst.resolve()))
