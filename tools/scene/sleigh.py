import sys; sys.path.insert(0,sys.argv[1]+'/work')
from props import *; from deer import *; import time
# usage: sleigh.py S mode frames...
mode=sys.argv[2]; frames=[float(x) for x in sys.argv[3:]] or [4]
Q=mode=='final'; W,H=(1500,460) if Q else (1300,399)
def scene(fr):
    reset(); random.seed(11); sc=setup(W,H,140 if Q else 40,f'sl_{int(round(fr)):02d}' if Q else 'sl_p',exposure=.35)
    gold=mat('gold',(.95,.64,.22),.2,metal=1); blue=mat('blue',(.008,.045,.24),.22,coat=1); dark=mat('dark',(.012,.018,.04),.4); lea=mat('lea',(.30,.015,.02),.45); wf=hairmat('wf',(.95,.96,.98)); fz=mat('fz',(.88,.9,.94),.9); rein=mat('rein',(.10,.035,.015),.5)
    brown=[hairmat('h%d'%i,c,.35) for i,c in enumerate(((.33,.20,.115),(.62,.54,.44),(.10,.07,.05)))]
    # --- reindeer team
    anchors=[]
    spots=[(0,-9.9,True,0),(-.95,-5.3,False,4.5),(.95,-5.0,False,1.5),(-.95,-.9,False,8.0),(.95,-.6,False,10.0)]
    for k,(dx,dy,rud,ph) in enumerate(spots):
        fs=(fr+ph)%12; parts=load_deer(fs,(dx,dy,0),rud,seed=k,tone=1.0-.06*(k%3))
        for o in parts:
            me=o.data; horn='Horns' in o.name
            if horn:
                for v in me.vertices: v.co.y-=.30; v.co.z-=.13
                continue
            mi=[me.materials[p.material_index].name for p in me.polygons]
            nm=len(me.materials); 
            for b in brown: me.materials.append(b)
            # split the coat by colour: body brown, chest and belly pale
            areas={}
            for p in me.polygons: areas.setdefault(p.material_index,0); areas[p.material_index]+=p.area
            order=sorted(areas,key=lambda a:-areas[a]); g1=o.vertex_groups.new(name='body'); g2=o.vertex_groups.new(name='pale')
            hoof=min(me.vertices,key=lambda v:v.co.z).co.z
            for p in me.polygons:
                if p.material_index==order[0]: g1.add(list(p.vertices),1,'REPLACE')
                elif p.material_index==order[1]: g2.add(list(p.vertices),1,'REPLACE')
            nose=min(me.vertices,key=lambda v:v.co.y).co.copy(); 
            fur(o,5200,.055,nm+1,14 if not Q else 26,.018,.0055,.12,seed=k+1,vg='body',brown=.006,norm=.012,tang=0)
            fur(o,3600,.10,nm+2,14 if not Q else 26,.03,.0055,.2,seed=k+9,vg='pale',brown=.012,norm=.02)
            for psx in o.particle_systems: psx.settings.object_align_factor=(0,.035,-.02)
            # strap rings around the chest and belly
            def ring(y0,m,off=.055,r=.032,zmin=1.35,sq=1):
                pts=[v.co for v in me.vertices if abs(v.co.y-y0)<.17 and v.co.z>zmin]
                if len(pts)<8: return None
                cz=sum(p.z for p in pts)/len(pts); out=[]
                for i in range(20):
                    a=i/20*2*math.pi; d=Vector((math.cos(a),0,math.sin(a))); e=max(((p.x*d.x+(p.z-cz)*d.z),i) for i,p in enumerate(pts))[0]; out.append((d.x*(e+off)*1.0,y0,cz+d.z*(e+off)))
                t=tube(out,r,m,cyclic=True); t.location=(dx,dy,0); return cz,max(p.z for p in pts),out
            a=ring(-.42,lea,.06,.045); b=ring(.42,lea,.05,.03)
            top=(dx,dy+.42,(b[1] if b else 2.9)+.03); sd=[(dx+s*.62,dy+.40,2.30) for s in (-1,1)]
            anchors.append((top,sd,(dx,dy-.42,2.2)))
            if a:
                for i in range(20):
                    x,y,z=a[2][i]
                    if z<a[0]+.35 and i%2==0: sphere((dx+x*1.06,dy+y-.05,z),.062,gold,16)
            if rud:
                np=Vector((dx,dy,0))+nose+Vector((0,-.02,.03)); sphere(np,.165,mat('nose',(1,.02,.02),.25,emit=(1,.035,.02),estr=7,coat=1),32); point(np+Vector((.1,-.35,.05)),10,(1,.10,.06),.1); info=np
    # --- sleigh: body profile extruded across x
    Y0=3.1; prof=[(0,.95),(.0,1.35),(-.22,1.75),(-.52,2.10),(-.42,2.32),(-.12,2.22),(.35,1.86),(.95,1.72),(1.7,1.74),(2.35,1.98),(2.8,2.55),(3.15,3.15),(3.52,3.42),(3.78,3.22),(3.62,2.55),(3.42,1.70),(3.05,1.08),(2.4,.86),(.6,.84)]
    def smoothp(P,n=6,cyc=True):
        R=[];m=len(P)
        for i in range(m if cyc else m-1):
            p0,p1,p2,p3=(P[(i+j)%m] if cyc else P[min(max(i+j,0),m-1)] for j in (-1,0,1,2))
            for t in [q/n for q in range(n)]: R.append(tuple(.5*((2*p1[c])+(-p0[c]+p2[c])*t+(2*p0[c]-5*p1[c]+4*p2[c]-p3[c])*t*t+(-p0[c]+3*p1[c]-3*p2[c]+p3[c])*t**3) for c in range(len(p0))))
        return R
    sp=smoothp(prof); HW=.98; import bmesh
    for s in (-1,1):
        me=bpy.data.meshes.new('side'); bm=bmesh.new(); f=bm.faces.new([bm.verts.new((s*HW,Y0+y,z)) for y,z in sp]); bmesh.ops.triangulate(bm,faces=[f]); bm.to_mesh(me); bm.free(); o=bpy.data.objects.new('side',me); link(o); me.materials.append(blue); so=o.modifiers.new('s','SOLIDIFY'); so.thickness=.09
        tube([(s*(HW+.02),Y0+y,z) for y,z in sp],.042,gold,cyclic=True,poly=True)
        scr=[(.55,1.25),(.75,1.48),(1.05,1.50),(1.18,1.30),(1.0,1.16),(.86,1.28)]
        for ox,fl in ((0,1),(2.75,-1)): tube([(s*(HW+.06),Y0+ox+fl*y,z) for y,z in smoothp(scr,6,False)],.024,gold,poly=True)
        for i in range(5):
            y,z=1.35+i*.17,1.36; sphere((s*(HW+.07),Y0+y,z),.035,gold,12)
        run=smoothp([(-1.35,1.05),(-1.62,1.02),(-1.72,.72),(-1.50,.40),(-1.05,.22),(-.2,.16),(1.4,.15),(3.2,.17),(4.0,.28),(4.35,.52)],6,False)
        tube([(s*.80,Y0+y,z) for y,z in run],.052,gold,poly=True)
        for y in (.35,1.5,2.75): tube([(s*.80,Y0+y,.17),(s*.86,Y0+y+.05,.55),(s*.90,Y0+y,.90)],.034,gold)
    box((0,Y0+1.6,1.0),(1.9,2.9,.12),dark); 
    fl=[(y,z) for y,z in sp if z>1.3 and y<.3]; 
    vs=[];fc=[]
    lip=[p for p in smoothp(prof[2:6],8,False)]; back=smoothp(prof[9:15],8,False)
    for L in (lip,back):
        vs=[];fc=[]
        for y,z in L: vs+=[(-HW,Y0+y,z),(HW,Y0+y,z)]
        for i in range(len(L)-1): fc.append((2*i,2*i+1,2*i+3,2*i+2))
        me=bpy.data.meshes.new('b'); me.from_pydata(vs,[],fc); o=bpy.data.objects.new('b',me); link(o); me.materials.append(blue); smooth(o); o.modifiers.new('s','SOLIDIFY').thickness=.08
    # --- Santa in his classic red suit and the blue hat
    red=texmat('red','velour_velvet',2.0,tint=(.42,.010,.014),nstr=1.4,sheen=.35,hsv=(.5,0,2.4)); skin=mat('skin',(.72,.40,.29),.5,sss=.12); rosy=mat('rosy',(.75,.25,.20),.5,sss=.1); blk=mat('blk',(.01,.01,.012),.3,coat=.5); cy=Y0+1.42
    sphere((0,cy+.10,2.25),.70,red,40,(1.0,.92,1.06)); sphere((0,cy+.02,2.78),.52,red,40,(1.08,.80,.72)); bpy.ops.mesh.primitive_torus_add(major_radius=.70,minor_radius=.062,location=(0,cy+.08,2.06)); t=bpy.context.object; t.data.materials.append(blk); smooth(t); t.scale=(1.02,.95,1); box((0,cy-.60,2.06),(.26,.06,.20),gold,bev=.02)
    trim=tube([(0,cy-.40,2.98),(0,cy-.60,2.60),(0,cy-.68,2.25),(0,cy-.62,1.85)],.075,fz); trim.data.materials.append(wf)
    for s in (-1,1):
        arm=tube([(s*.50,cy-.02,2.92),(s*.66,cy-.20,2.62),(s*.60,cy-.62,2.40),(s*.36,cy-1.00,2.52)],1,red,radii=[.20,.21,.18,.15],res=16)
        c=sphere((s*.35,cy-1.02,2.53),.155,fz,20,(1,.7,1)); c.data.materials.append(wf); fur(c,700,.05,2,18,.02,.004,.1); sphere((s*.31,cy-1.17,2.56),.125,blk,20,(1,1.2,.9))
    hx,hy,hz=0,cy-.16,3.36; sphere((hx,hy,hz),.33,skin,40,(.94,1,1.08)); sphere((0,hy-.345,hz+.0),.072,rosy,20)
    for s in (-1,1):
        sphere((s*.17,hy-.255,hz-.035),.095,rosy,20,(1,.7,.8)); sphere((s*.125,hy-.302,hz+.095),.032,blk,14); b=sphere((s*.135,hy-.30,hz+.18),.055,fz,14,(1.5,.55,.5)); b.data.materials.append(wf); fur(b,160,.06,2,16,.02,.004,.2)
    be=sphere((0,hy-.13,hz-.24),.30,fz,32,(1.0,.80,1.0)); be.data.materials.append(wf); ps=fur(be,1500,.34,2,26,.05,.0045,.35,brown=.05); ps.settings.object_align_factor=(0,-.05,-.16)
    mu=sphere((0,hy-.31,hz-.115),.10,fz,20,(1.7,.55,.55)); mu.data.materials.append(wf); ps=fur(mu,420,.13,2,22,.03,.004,.4,brown=.02); ps.settings.object_align_factor=(0,-.02,-.06)
    ha=sphere((0,hy+.10,hz-.02),.33,fz,28,(1.05,.9,1.05)); ha.data.materials.append(wf); ps=fur(ha,1100,.16,2,20,.04,.0045,.3,brown=.03); ps.settings.object_align_factor=(0,.05,-.10)
    santa_hat((0,hy+.03,hz+.20),.74,(-.14,0,math.pi/2),1)
    # --- sack and gifts
    vel=texmat('sackm','velour_velvet',1.6,tint=(.02,.10,.40),nstr=1.6,sheen=.3,hsv=(.5,0,2.2)); sk=sphere((0,Y0+2.72,2.42),.80,vel,48,(1.05,.80,1.12)); d=sk.modifiers.new('d','DISPLACE'); tx=bpy.data.textures.new('c','CLOUDS'); tx.noise_scale=.55; d.texture=tx; d.strength=.16; sphere((0,Y0+2.74,3.20),.42,vel,32,(1.2,.9,.55)); bpy.ops.mesh.primitive_torus_add(major_radius=.40,minor_radius=.04,location=(0,Y0+2.74,3.18)); bpy.context.object.data.materials.append(gold)
    P=[paper('p1',(.65,.02,.03)),paper('p2',(.80,.85,.93),rough=.25,metal=.6),paper('p3',(.03,.30,.13)),paper('p4',(.85,.55,.17),rough=.25,metal=.9),paper('p5',(.05,.30,.78))]; R=[ribbon_mat('r1',(.90,.58,.16)),ribbon_mat('r2',(.02,.16,.62)),ribbon_mat('r3',(.9,.92,.97))]
    for i,(x,y,z,w,d_,h,p,r,rz,tl) in enumerate(((.45,2.62,3.28,.50,.44,.42,0,0,.3,(.15,-.1)),(-.35,2.80,3.34,.46,.46,.50,4,2,-.4,(-.1,.12)),(.05,2.40,3.42,.36,.36,.34,3,1,.7,(.1,.2)),(.72,2.15,1.95,.46,.52,.52,1,1,.1,(0,0)),(.10,2.95,3.72,.32,.32,.30,2,0,.2,(.1,.1)))): gift((x,Y0+y,z),(w,d_,h),P[p],R[r],rz,seed=i,tilt=tl)
    # --- harness lines
    for s in (-1,1):
        hand=(s*.31,cy-1.22,2.58); near=[a for a in anchors[1:] if (a[0][0]>0)==(s>0)]; near.sort(key=lambda a:-a[0][1]); pts=[hand]+[(a[0][0],a[0][1],a[0][2]+.05) for a in near]
        mid=[]
        for A,B in zip(pts,pts[1:]): mid+= [A,tuple((A[i]+B[i])/2-(.20 if i==2 else 0) for i in range(3))]
        tube(mid+[pts[-1]],.018,rein)
        tube([(s*.72,Y0-1.45,1.0)]+[p for a in near for p in (a[1][0 if s<0 else 1],)],.026,lea,poly=True); tube([(s*.72,Y0-1.45,1.0),(s*.70,Y0-.1,1.15)],.03,gold,poly=True)
        last=near[-1]; ru=anchors[0]; tube([last[1][0 if s<0 else 1],(s*.60,-7.2,2.05),ru[1][0 if s<0 else 1]],.022,lea); tube([(last[0][0],last[0][1],last[0][2]+.05),(s*.45,-7.4,2.62),(0,ru[0][1],ru[0][2]+.04)],.016,rein)
    world(.55,rot=1.1,tint=(.6,.78,1.2,1)); area((9,-9,9),(0,-3,2),6,1900,(1,.88,.72)); area((8,9,7),(0,3,2),5,1300,(1,.84,.66)); area((-9,-2,9),(0,-2,2),7,1900,(.48,.70,1)); area((7,-2,-5),(0,-2,2),7,420,(.40,.60,1)); point((1.6,cy-1.6,3.4),60,(1,.78,.5),.3)
    cam((38,-7.75,5.2),(0,-2.85,2.42),50); sc.camera.data.type='ORTHO'; sc.camera.data.ortho_scale=21.7
    from bpy_extras.object_utils import world_to_camera_view as w2c
    bpy.context.view_layer.update(); v=w2c(sc,sc.camera,info); print('NOSE',int(round(fr)),round(v.x,4),round(1-v.y,4)); render()
for fr in frames: t=time.time(); scene(fr); print('T',fr,round(time.time()-t,1),flush=True)
