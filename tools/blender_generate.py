"""Run inside Blender. Declarative meshes, materials, armatures and keyframes.
Never execute model-generated Python or eval arbitrary strings.
"""
import bpy,json,math,pathlib,sys
src,dst=map(pathlib.Path,sys.argv[sys.argv.index('--')+1:]);spec=json.loads(src.read_text(encoding='utf-8-sig'))
if dst.exists():raise FileExistsError(dst)
def vec(v,n,limit=1000):
    if not isinstance(v,list) or len(v)!=n or any(type(x) not in (float,int) or not math.isfinite(x) or abs(x)>limit for x in v):raise ValueError('Invalid vector')
    return v
items=spec.get('objects',[])
rig=spec.get('rig')
if not isinstance(items,list) or len(items)>128 or (not items and not rig):raise ValueError('1–128 objects allowed')
bpy.ops.object.select_all(action='SELECT');bpy.ops.object.delete(use_global=False)
scene=bpy.context.scene;scene.render.fps=30;scene.frame_start=1;scene.frame_end=120
def segments(style):
    # Rest coordinates in Blender's Z-up space. The bone origin is the pivot.
    if style not in ('R6','R15'):
        raise ValueError('Choose an R6 or R15 hierarchy')
    detailed=style=='R15'
    torso='UpperTorso' if detailed else 'Torso'
    result=[('HumanoidRootPart',None,(0,0,2.1),(0,0,2.4),0)]
    if detailed:
        result.append(('LowerTorso','HumanoidRootPart',(0,0,2.0),(0,0,2.65),1.5))
    result.extend([(torso,'LowerTorso' if detailed else 'HumanoidRootPart',(0,0,2.65 if detailed else 2.0),(0,0,3.8),1.8),
                   ('Head',torso,(0,0,3.8),(0,0,4.8),1.1)])
    for side,sign in [('Left',1),('Right',-1)]:
        for limb,x,top,base,width in [('Arm',1.18,3.65,1.85,.52),('Leg',.45,2.,0.,.74)]:
            x*=sign
            parent=torso if limb=='Arm' or not detailed else 'LowerTorso'
            if detailed:
                end='Hand' if limb=='Arm' else 'Foot'
                spans=[(side+'Upper'+limb,top,top-(top-base)*.46),
                       (side+'Lower'+limb,top-(top-base)*.46,base+.28),
                       (side+end,base+.28,base)]
            else:
                spans=[(side+' '+limb,top,base)]
            for name,start,stop in spans:
                result.append((name,parent,(x,0,start),(x,0,stop),width))
                parent=name
    return result

def bind(mesh,arm,bone):
    mesh.parent=arm
    group=mesh.vertex_groups.new(name=bone)
    group.add(list(range(len(mesh.data.vertices))),1.,'REPLACE')
    modifier=mesh.modifiers.new('Rig','ARMATURE')
    modifier.object=arm

def create_rig(rig):
    bones=segments(rig.get('type'))
    data=bpy.data.armatures.new('Roblox hierarchy')
    arm=bpy.data.objects.new(rig['type']+' Armature',data)
    bpy.context.collection.objects.link(arm)
    bpy.context.view_layer.objects.active=arm
    arm.select_set(True)
    bpy.ops.object.mode_set(mode='EDIT')
    for name,parent,head,tail,_ in bones:
        bone=data.edit_bones.new(name)
        bone.head=head;bone.tail=tail
        if parent:bone.parent=data.edit_bones[parent]
    bpy.ops.object.mode_set(mode='OBJECT')
    if rig.get('block_meshes',True):
        material=bpy.data.materials.new('Rig reference material')
        material.diffuse_color=(.31,.54,.79,1.)
        for name,_,head,tail,width in bones:
            if not width:continue
            loc=tuple((a+b)/2 for a,b in zip(head,tail))
            bpy.ops.mesh.primitive_cube_add(size=1,location=loc)
            mesh=bpy.context.object;mesh.name=name
            mesh.scale=(width,min(width,.85),abs(tail[2]-head[2])*.97)
            mesh.data.materials.append(material)
            bind(mesh,arm,name)
    keys=rig.get('pose_keys',[])
    if not isinstance(keys,list) or len(keys)>256:raise ValueError('At most 256 bone keys')
    for key in keys:
        frame=key.get('frame');bone=arm.pose.bones.get(key.get('bone',''))
        if bone is None or type(frame)!=int or not 1<=frame<=120:raise ValueError('Invalid pose key target')
        bone.rotation_mode='XYZ'
        bone.rotation_euler=[math.radians(n) for n in vec(key['rotation_degrees'],3,360)]
        bone.keyframe_insert(data_path='rotation_euler',frame=frame)
    return arm

def custom_mesh(spec, name):
    vertices = spec.get('vertices')
    faces = spec.get('faces')
    if not isinstance(vertices, list) or not 3 <= len(vertices) <= 2048:
        raise ValueError('Custom mesh needs 3–2048 vertices')
    if not isinstance(faces, list) or not 1 <= len(faces) <= 2048:
        raise ValueError('Custom mesh needs 1–2048 faces')
    vertices = [vec(vertex, 3) for vertex in vertices]
    for face in faces:
        if (not isinstance(face, list) or len(face) not in (3, 4)
                or any(type(index) is not int or not 0 <= index < len(vertices) for index in face)
                or len(set(face)) != len(face)):
            raise ValueError('Custom mesh faces must use distinct triangle or quad indices')
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(vertices, [], faces)
    if mesh.validate(verbose=False):
        raise ValueError('Custom mesh contains invalid geometry')
    mesh.update()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj

arm=create_rig(rig) if rig is not None else None
for x in items:
    typ=x['kind'];name=x['name'];loc=vec(x.get('location',[0,0,0]),3);rot=vec(x.get('rotation_degrees',[0,0,0]),3);scale=vec(x.get('scale',[1,1,1]),3);color=vec(x.get('color',[0.6,0.6,0.6]),3,1)
    if not isinstance(name,str) or not 1<=len(name)<=80 or any(a<=0 for a in scale) or any(a<0 for a in color):raise ValueError('Invalid object')
    if typ=='mesh':o=custom_mesh(x,name)
    elif typ=='cube':bpy.ops.mesh.primitive_cube_add(size=2,location=loc)
    elif typ=='sphere':bpy.ops.mesh.primitive_uv_sphere_add(segments=16,ring_count=8,location=loc)
    elif typ=='cylinder':bpy.ops.mesh.primitive_cylinder_add(vertices=16,location=loc)
    elif typ=='cone':bpy.ops.mesh.primitive_cone_add(vertices=16,location=loc)
    else:raise ValueError('Unknown primitive')
    if typ!='mesh':o=bpy.context.object
    o.name=name;o.location=loc;o.scale=scale;o.rotation_euler=[math.radians(a) for a in rot]
    mat=bpy.data.materials.new(name+' Material');mat.diffuse_color=(*color,1);mat.use_nodes=True;mat.node_tree.nodes.get('Principled BSDF').inputs['Base Color'].default_value=(*color,1);o.data.materials.append(mat)
    if 'bone' in x:
        if arm is None or x['bone'] not in arm.data.bones:raise ValueError('Unknown skinning bone')
        bind(o,arm,x['bone'])
    keys=x.get('keyframes',[])
    if len(keys)>32:raise ValueError('Too many keyframes')
    for k in keys:
        f=k['frame'];
        if type(f)!=int or not 1<=f<=120:raise ValueError('Frame outside range')
        for field,prop in [('location','location'),('rotation_degrees','rotation_euler'),('scale','scale')]:
            if field in k:
                v=vec(k[field],3);setattr(o,prop,[math.radians(a) for a in v] if field=='rotation_degrees' else v);o.keyframe_insert(data_path=prop,frame=f)
scene.frame_set(1);bpy.ops.wm.save_as_mainfile(filepath=str(dst.resolve()))
