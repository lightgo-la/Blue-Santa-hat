import bpy, math, random, sys
from mathutils import Vector, Matrix
S=sys.argv[1]
def reset(): bpy.ops.wm.read_factory_settings(use_empty=True)
def setup(w,h,samples=96,out='x',exposure=0.0,look='AgX - Medium High Contrast'):
    sc=bpy.context.scene; sc.render.engine='CYCLES'
    p=bpy.context.preferences.addons['cycles'].preferences; p.compute_device_type='OPTIX'; p.get_devices()
    for d in p.devices: d.use=(d.type=='OPTIX')
    sc.cycles.device='GPU'; sc.cycles.samples=samples; sc.cycles.use_denoising=True
    try: sc.cycles.denoiser='OPTIX'
    except Exception: pass
    sc.cycles.transparent_max_bounces=24; sc.cycles.max_bounces=8; sc.cycles.sample_clamp_indirect=6
    sc.render.film_transparent=True; sc.render.resolution_x=w; sc.render.resolution_y=h; sc.render.resolution_percentage=100
    sc.render.image_settings.file_format='PNG'; sc.render.image_settings.color_mode='RGBA'
    sc.view_settings.view_transform='AgX'; sc.view_settings.look=look; sc.view_settings.exposure=exposure
    sc.render.filepath=f'{S}/out/{out}.png'; return sc
def world(strength=0.5,rot=0,tint=(1,1,1,1),hdr='snowy_hillside_1k.hdr'):
    w=bpy.data.worlds.new('W'); bpy.context.scene.world=w; w.use_nodes=True; n=w.node_tree.nodes; l=w.node_tree.links; n.clear()
    tc=n.new('ShaderNodeTexCoord'); mp=n.new('ShaderNodeMapping'); mp.inputs['Rotation'].default_value[2]=rot
    e=n.new('ShaderNodeTexEnvironment'); e.image=bpy.data.images.load(f'{S}/hdr/{hdr}')
    mx=n.new('ShaderNodeMix'); mx.data_type='RGBA'; mx.blend_type='MULTIPLY'; mx.inputs[0].default_value=1; mx.inputs[7].default_value=tint
    b=n.new('ShaderNodeBackground'); b.inputs[1].default_value=strength; o=n.new('ShaderNodeOutputWorld')
    l.new(tc.outputs['Generated'],mp.inputs[0]); l.new(mp.outputs[0],e.inputs[0]); l.new(e.outputs[0],mx.inputs[6]); l.new(mx.outputs[2],b.inputs[0]); l.new(b.outputs[0],o.inputs[0])
def cam(loc,target,lens=50,ortho=None):
    c=bpy.data.cameras.new('C'); o=bpy.data.objects.new('C',c); bpy.context.collection.objects.link(o); o.location=loc
    o.rotation_euler=(Vector(target)-Vector(loc)).to_track_quat('-Z','Y').to_euler(); c.lens=lens
    if ortho: c.type='ORTHO'; c.ortho_scale=ortho
    bpy.context.scene.camera=o; return o
def area(loc,target,size,power,color=(1,1,1)):
    l=bpy.data.lights.new('A','AREA'); l.energy=power; l.size=size; l.color=color; o=bpy.data.objects.new('A',l); bpy.context.collection.objects.link(o)
    o.location=loc; o.rotation_euler=(Vector(target)-Vector(loc)).to_track_quat('-Z','Y').to_euler(); o.visible_camera=False; return o
def point(loc,power,color,r=0.05):
    l=bpy.data.lights.new('P','POINT'); l.energy=power; l.color=color; l.shadow_soft_size=r; o=bpy.data.objects.new('P',l); bpy.context.collection.objects.link(o); o.location=loc; return o
def mat(name,color=(.8,.8,.8,1),rough=.5,metal=0,emit=None,estr=0,coat=0,sheen=0,trans=0,sss=0):
    m=bpy.data.materials.new(name); m.use_nodes=True; b=m.node_tree.nodes['Principled BSDF']; I=b.inputs
    if len(color)==3: color=(*color,1)
    I['Base Color'].default_value=color; I['Roughness'].default_value=rough; I['Metallic'].default_value=metal
    I['Coat Weight'].default_value=coat; I['Sheen Weight'].default_value=sheen; I['Transmission Weight'].default_value=trans; I['Subsurface Weight'].default_value=sss
    if emit: I['Emission Color'].default_value=(*emit[:3],1); I['Emission Strength'].default_value=estr
    return m
def texmat(name,tex,scale=1.0,tint=None,nstr=1.0,rough_mul=1.0,coat=0,sheen=0,box=True,hsv=None,metal=0):
    m=mat(name,coat=coat,sheen=sheen,metal=metal); nt=m.node_tree; n=nt.nodes; l=nt.links; b=n['Principled BSDF']
    tc=n.new('ShaderNodeTexCoord'); mp=n.new('ShaderNodeMapping'); mp.inputs['Scale'].default_value=(scale,)*3; l.new(tc.outputs['Object'],mp.inputs[0])
    def im(s,nc):
        t=n.new('ShaderNodeTexImage'); t.image=bpy.data.images.load(f'{S}/tex/{tex}_{s}.jpg',check_existing=True)
        if nc: t.image.colorspace_settings.name='Non-Color'
        if box: t.projection='BOX'; t.projection_blend=.2
        l.new(mp.outputs[0],t.inputs[0]); return t
    d=im('diff',False); c=d.outputs[0]
    if hsv:
        h=n.new('ShaderNodeHueSaturation'); h.inputs[0].default_value,h.inputs[1].default_value,h.inputs[2].default_value=hsv; l.new(c,h.inputs[4]); c=h.outputs[0]
    if tint:
        mx=n.new('ShaderNodeMix'); mx.data_type='RGBA'; mx.blend_type='MULTIPLY'; mx.inputs[0].default_value=1; mx.inputs[7].default_value=(*tint,1); l.new(c,mx.inputs[6]); c=mx.outputs[2]
    l.new(c,b.inputs['Base Color'])
    r=im('rough',True); ma=n.new('ShaderNodeMath'); ma.operation='MULTIPLY'; ma.inputs[1].default_value=rough_mul; l.new(r.outputs[0],ma.inputs[0]); l.new(ma.outputs[0],b.inputs['Roughness'])
    nr=im('nor',True); nm=n.new('ShaderNodeNormalMap'); nm.inputs[0].default_value=nstr; l.new(nr.outputs[0],nm.inputs[1]); l.new(nm.outputs[0],b.inputs['Normal']); return m
def link(o): bpy.context.collection.objects.link(o); return o
def smooth(o):
    for p in o.data.polygons: p.use_smooth=True
    return o
def sphere(loc,r,m,seg=32,scale=(1,1,1),rot=(0,0,0)):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=seg,ring_count=seg//2,radius=r,location=loc,rotation=rot); o=bpy.context.object; o.scale=scale; o.data.materials.append(m); return smooth(o)
def cyl(loc,r,h,m,rot=(0,0,0),v=32,r2=None,bev=0):
    if r2 is None: bpy.ops.mesh.primitive_cylinder_add(vertices=v,radius=r,depth=h,location=loc,rotation=rot)
    else: bpy.ops.mesh.primitive_cone_add(vertices=v,radius1=r,radius2=r2,depth=h,location=loc,rotation=rot)
    o=bpy.context.object; o.data.materials.append(m); smooth(o)
    if bev: bevel(o,bev)
    else:
        md=o.modifiers.new('e','EDGE_SPLIT'); md.split_angle=.6
    return o
def bevel(o,w,seg=3): 
    b=o.modifiers.new('b','BEVEL'); b.width=w; b.segments=seg; b.limit_method='ANGLE'; return o
def box(loc,dim,m,rot=(0,0,0),bev=0.01):
    bpy.ops.mesh.primitive_cube_add(size=1,location=loc,rotation=rot); o=bpy.context.object; o.scale=dim; bpy.ops.object.transform_apply(location=False,rotation=False,scale=True)
    o.data.materials.append(m); smooth(o)
    if bev: bevel(o,bev)
    return o
def tube(pts,r,m,cyclic=False,radii=None,res=8,poly=False):
    c=bpy.data.curves.new('T','CURVE'); c.dimensions='3D'; c.bevel_depth=r; c.bevel_resolution=res//2; c.resolution_u=12; c.use_fill_caps=True
    s=c.splines.new('POLY' if poly else 'NURBS'); s.points.add(len(pts)-1)
    for i,p in enumerate(pts): s.points[i].co=(*p,1); s.points[i].radius=radii[i] if radii else 1
    s.use_cyclic_u=cyclic
    if not poly: s.order_u=4; s.use_endpoint_u=not cyclic
    o=bpy.data.objects.new('T',c); link(o); c.materials.append(m); return o
def fur(o,count,length,m_index=1,children=20,rough=.02,rad=.003,clump=.2,seed=1,vg=None,brown=0,tang=0,norm=None):
    md=o.modifiers.new('F','PARTICLE_SYSTEM'); ps=o.particle_systems[-1]; s=ps.settings; s.type='HAIR'; s.count=count; s.hair_length=length; s.hair_step=4
    s.child_type='INTERPOLATED'; s.rendered_child_count=children; s.child_percent=0 if hasattr(s,'child_percent') else 0
    s.roughness_2=rough; s.roughness_endpoint=rough; s.clump_factor=clump; s.root_radius=1; s.tip_radius=.2; s.radius_scale=rad; s.material=m_index
    s.use_advanced_hair=True; s.brownian_factor=brown; ps.seed=seed
    if tang: s.tangent_factor=tang
    if norm is not None: s.normal_factor=norm
    if vg: ps.vertex_group_density=vg
    s.render_step=4; return ps
def hairmat(name,color,rough=.4):
    m=bpy.data.materials.new(name); m.use_nodes=True; n=m.node_tree.nodes; n.clear(); h=n.new('ShaderNodeBsdfHairPrincipled'); h.parametrization='COLOR'; h.inputs['Color'].default_value=(*color,1)
    h.inputs['Roughness'].default_value=rough; o=n.new('ShaderNodeOutputMaterial'); m.node_tree.links.new(h.outputs[0],o.inputs[0]); return m
def append_fir(names):
    with bpy.data.libraries.load(S+'/fir/fir.blend',link=False) as (a,b): b.objects=[n for n in a.objects if n in names]
    r=[]
    for n in names:
        o=bpy.data.objects[n]; link(o); o.location=(0,0,0); r.append(o)
    return r
def render(): bpy.ops.render.render(write_still=True)
