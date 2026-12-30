from common import *
import bmesh
def coat(name,scale=9):
    m=mat(name,rough=.62,sheen=.25); return m
def load_deer(frame,parent_loc=(0,0,0),rudolph=False,seed=1,furlen=.055,tone=1.0,harness=True,hair=True):
    """Import the CC0 stag, pose it at a gallop frame, bake to mesh, then give it fur, eyes, harness."""
    before=set(bpy.data.objects); bpy.ops.import_scene.gltf(filepath=S+'/glb/tQdzbZ1Cmw.glb'); new=[o for o in bpy.data.objects if o not in before]
    arm=[o for o in new if o.type=='ARMATURE'][0]; arm.animation_data_create()
    for t in list(arm.animation_data.nla_tracks): arm.animation_data.nla_tracks.remove(t)
    act=[a for a in bpy.data.actions if a.name.split('.')[0]=='Gallop'][-1]; arm.animation_data.action=act
    try: arm.animation_data.action_slot=act.slots[0]
    except Exception: pass
    bpy.context.scene.frame_set(int(frame),subframe=frame-int(frame)); dg=bpy.context.evaluated_depsgraph_get(); out=[]
    for o in new:
        if o.type!='MESH' or o.name.startswith('Ico'): continue
        e=o.evaluated_get(dg); me=bpy.data.meshes.new_from_object(e); me.transform(o.matrix_world)
        bm=bmesh.new(); bm.from_mesh(me); bmesh.ops.remove_doubles(bm,verts=bm.verts,dist=.004); bm.to_mesh(me); bm.free()
        n=bpy.data.objects.new('D_'+o.name,me); link(n); out.append(n)
    for o in new: bpy.data.objects.remove(o,do_unlink=True)
    for o in out:
        horn='Horns' in o.name
        for p in o.data.polygons: p.use_smooth=True
        md=o.modifiers.new('s','SUBSURF'); md.levels=1 if horn else 2; md.render_levels=2
        o.location=parent_loc
        for i,m in enumerate(o.data.materials):
            b=m.node_tree.nodes['Principled BSDF']; c=list(b.inputs['Base Color'].default_value)
            if horn: nm=mat('antler',(.20,.125,.07),.55); nm.node_tree; o.data.materials[i]=nm
            else:
                base=m.name.split('.0')[0:]; key=m.name
                o.data.materials[i]=mat('skin',[x*.55*tone for x in c[:3]],.7)
    return out
