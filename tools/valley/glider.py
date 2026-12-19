"""Bake the original Berry Express candy courier and separate propeller.

Blender 5.3+ -b -t 2 --factory-startup --python-exit-code 1 -P glider.py
Optional arguments after -- are --preview, --blend and --out=<directory>.
Models in metres. GLB nose -Z. Propeller offset (0, 0, -1.25), spin on Z.
No textures, add-ons, external fonts or Python packages are needed.
"""
import bpy
from mathutils import Vector as V
from math import sin, cos, tau, pi, sqrt, radians
from pathlib import Path
import sys, json, struct

args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
OUT = Path(next((s[6:] for s in args if s.startswith('--out=')), Path(__file__).resolve().parent))
OUT.mkdir(exist_ok=True, parents=True)
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene

def rgba(c):
    def linear(i):
        c0 = int(c[i:i+2], 16)/255
        return c0/12.92 if c0 <= 0.04045 else ((c0+0.055)/1.055)**2.4
    return (*[linear(i) for i in [0, 2, 4]], 1.0)

def palette(label, color, roughness, metal=0.0):
    mat = bpy.data.materials.new(label)
    mat.use_nodes = True
    mat.diffuse_color = rgba(color)
    mat.roughness, mat.metallic = roughness, metal
    bs = mat.node_tree.nodes.get('Principled BSDF')
    bs.inputs['Base Color'].default_value = mat.diffuse_color
    bs.inputs['Roughness'].default_value = roughness
    bs.inputs['Metallic'].default_value = metal
    return mat

RED = palette('Strawberry lacquer','DA2F40',.26,.075)
JAM = palette('Cherry preserves','951B39',.35,.04)
PINK = palette('Raspberry drop','FF6653',.30)
WHITE = palette('Royal icing','FFF1CE',.36)
GOLD = palette('Spun brass','EFA446',.30,.58)
COCOA = palette('Roast cocoa','512737',.38,.08)
BLACK = palette('Bittersweet','251B2C',.42)
MAPLE = palette('Caramel biscuit','BF672E',.53)
HONEY = palette('Waffle ridges','F5AE4F',.44)
TEAL = palette('Mint glass','13889F',.175,.31)
AZURE = palette('Sky reflection','53D3D7',.23,.14)
DARK = palette('Petrol enamel','114653',.28,.26)

verts, polys, colors, soft = [], [], [], []
def add(v):
    verts.append(tuple(v))
    return len(verts)-1
def face(indices, color, smooth=True):
    polys.append(indices)
    colors.append(color)
    soft.append(smooth)
def connect(a,b,color,invert=False,smooth=True,closed=True):
    n=len(a)
    assert n == len(b)
    for j in range(n-int(not closed)):
        i=(j+1)%n
        q = [a[j], a[i], b[i], b[j]]
        c = color(j) if callable(color) else color
        face(q[::-1] if invert else q, c, smooth)
def cap(ring, color, reverse=False):
    face(ring[::-1] if reverse else ring, color, False)

def mesh(name):
    data=bpy.data.meshes.new(name+' surfaces')
    data.from_pydata(verts,[],polys)
    mats=list(dict.fromkeys(colors))
    for m in mats: data.materials.append(m)
    for p,mat,s in zip(data.polygons,colors,soft):
        p.material_index=mats.index(mat)
        p.use_smooth=s
    assert not data.validate(verbose=True)
    data.update()
    ob=bpy.data.objects.new(name, data)
    scene.collection.objects.link(ob)
    print(name, len(verts), 'vertices,',sum(len(p)-2 for p in polys),'triangles,',len(mats),'materials')
    verts.clear(); polys.clear(); soft.clear(); colors.clear()
    return ob

def spoke_basis(direction):
    n=V(direction).normalized()
    u=n.cross(V((0,0,1)) if abs(n.z)<.8 else V((0,1,0))).normalized()
    return u,n.cross(u)
def rod(p,q,r,m,n=8,end=None,seal=True):
    p,q=V(p),V(q)
    u,v=spoke_basis(q-p)
    ring = [u*cos(t*tau/n)+v*sin(t*tau/n) for t in range(n)]
    a=[add(p+axis*r) for axis in ring]
    b=[add(q+axis*(r if end is None else end)) for axis in ring]
    connect(a,b,m)
    if seal:
        cap(a,m,True)
        cap(b,m)
def line(points, radius, mat, n=6, cyclic=False):
    pts=list(map(V,points))
    rings=[]
    prev=None
    for i,p in enumerate(pts):
        back = pts[i-1] if i or cyclic else pts[0]
        front = pts[(i+1)%len(pts)] if i<len(pts)-1 or cyclic else pts[-1]
        d=(front-back).normalized()
        if prev is None: u,v=spoke_basis(d)
        else:
            u=(prev-d*d.dot(prev)).normalized()
            v=d.cross(u)
        rings.append([add(p+radius*(u*cos(t*tau/n)+v*sin(t*tau/n))) for t in range(n)])
        prev=u
    for a,b in zip(rings,rings[1:]): connect(a,b,mat)
    if cyclic: connect(rings[-1],rings[0],mat)
    else: cap(rings[0],mat,True); cap(rings[-1],mat)
def bead(p,size,mat,n=10,k=6):
    p=V(p); size=V(size)
    a=add(p-V((0,0,size.z)))
    prev=None
    for i in range(1,k):
        elev=pi*(i/k-.5)
        ring=[add(p+size*V((cos(t*tau/n)*cos(elev),sin(t*tau/n)*cos(elev),sin(elev)))) for t in range(n)]
        if prev: connect(prev,ring,mat)
        else:
            for j in range(n): face([a,ring[(j+1)%n],ring[j]],mat)
        prev=ring
    b=add(p+V((0,0,size.z)))
    for j in range(n): face([prev[j],prev[(j+1)%n],b],mat)

def spinner(profile,n,mat,location=(0,0,0),angles=None):
    # Profile tuples are longitudinal position, radius, optional height and vertical lift.
    center=V(location)
    if angles is None: angles=[tau*i/n for i in range(n)]
    prev=None
    for i,spec in enumerate(profile):
        y,rx=spec[:2]
        rz=spec[2] if len(spec)>=3 else rx
        dz=spec[3] if len(spec)>=4 else 0
        ring=[add(center+V((sin(t)*rx,y,dz+cos(t)*rz))) for t in angles]
        m=mat(i) if callable(mat) else mat
        if prev:
            connect(prev,ring,m)
        else: cap(ring,m(0) if callable(m) else m,True)
        prev=ring
    cap(ring,m(0) if callable(m) else m)

def badge(center,u,v,depth,mat,arms=4):
    center,u,v,depth=map(V,(center,u,v,depth))
    ring=[add(center+(u*cos(pi*i/arms)+v*sin(pi*i/arms))*(1 if i%2==0 else .406)) for i in range(2*arms)]
    apex=add(center+depth)
    for j in range(len(ring)):
        tri=[ring[j],ring[(j+1)%len(ring)],apex]
        face(tri if u.cross(v).dot(depth)>0 else tri[::-1],mat,False)

# Fuselage. A pair of narrow highlights follows the tapered aft body.
p=[(-1.415,.028,.033,.119),(-1.38,.065,.068,.117),(-1.20,.094,.11,.104),
   (-.93,.119,.136,.083),(-.69,.159,.174,.055),(-.48,.218,.218,.026),
   (-.25,.278,.258,.013),(.02,.321,.294,.0),(.28,.36,.333,-.005),
   (.61,.366,.343,-.005),(.82,.346,.325,.0),(.94,.316,.307,.0)]
angles=[0,17,34,51,61,66,79,93,100,104,119,135,154,168,180]
angles=angles+[360-v for v in angles[-2:0:-1]]
def fuselage(i):
    def material(j):
        t=(angles[j]+(angles[j+1] if j+1<len(angles) else 360))*.5
        t=min(t,360-t)
        if 61<t<66 or 79<t<93: return WHITE
        if 100<t<104: return GOLD
        if t>119: return JAM
        return RED
    return material
spinner(p,len(angles),fuselage,angles=list(map(radians,angles)))
spinner([(.818,.343,.327),(.834,.355,.332),(.88,.35,.33),(.903,.343,.324)],24,GOLD)
spinner([(.884,.331,.314),(.92,.336,.32),(1.107,.314,.30),(1.14,.29,.282)],24,COCOA)
for j in range(16):
    a=tau*j/16
    u=V((sin(a),0,cos(a)))
    rod(u*.318+V((0,.91,0)),u*.297+V((0,1.092,0)),.038,BLACK,6,end=.032)
    rod(u*.32+V((0,.93,0)),u*.303+V((0,1.06,0)),.036,COCOA,6,end=.033,seal=False)
spinner([(1.063,.303),(1.08,.33),(1.12,.329),(1.14,.311)],24,GOLD)
spinner([(1.11,.321),(1.137,.33),(1.175,.315),(1.199,.27),(1.215,.21),(1.222,.125)],24,RED)
spinner([(1.212,.172),(1.23,.168),(1.238,.13)],20,GOLD)
spinner([(1.23,.095),(1.26,.095)],16,BLACK)

# Stretched mint-glass bubble set in a gold cockpit coaming.
center=(0,-.24,.218)
bead(center,(.275,.425,.101),DARK,22,6)
bead((0,-.24,.224),(.251,.401,.353),TEAL,24,12)
for z0,r,m in [(.263,.022,GOLD),(.24,.018,COCOA)]:
    line([(.255*sin(t*tau/24),-.24+.408*cos(t*tau/24),z0) for t in range(24)],r,m,6,True)
for y in [-.415,-.081]:
    f=sqrt(1-((y+.24)/.401)**2)
    line([(.251*f*cos(.105+(pi-.21)*t/12),y,.224+.353*f*sin(.105+(pi-.21)*t/12)) for t in range(13)],.014,GOLD,6)
line([(0,-.24-.401*cos(.11+(pi-.22)*t/16),.224+.353*sin(.11+(pi-.22)*t/16)) for t in range(17)],.014,GOLD,6)
for sign in (-1,1):
    # an arc of reflected sky on either side
    line([(sign*.252*cos(t),-.255,.224+.354*sin(t)) for t in [.61,.78,.94,1.09]],.010,AZURE,5)
    bead((sign*.084,-.25,.558),(.014,.029,.012),WHITE,7,4)

# Main wings, curved slices of waffle with a piped tip and jam filling.
def waffle_wing(span,y0,z0,chord,top):
    # Boundaries are also used to clip the wafer embossing.
    sections=[(0,1),(.17,1),(.33,.988),(.55,.966),(.645,.939),(.681,.927),(.712,.919),
              (.746,.907),(.77,.896),(.814,.875),(.88,.848),(.923,.797),(.96,.698),(.985,.51),(.997,.28),(1,.1)]
    yz=[(.50,-.003),(.488,.023),(.435,.047),(.31,.057),(-.33,.057),(-.439,.044),(-.488,.024),
        (-.50,0),(-.49,-.012),(-.47,-.023),(-.425,-.036),(.40,-.036),(.468,-.027),(.49,-.014)]
    def station(x):
        norm=abs(x)/span
        for (l,w),(r,h) in zip(sections,sections[1:]):
            if norm <= r: break
        width=w+(h-w)*(norm-l)/(r-l)
        cy=y0-norm*.105
        z=z0+norm*.067+max(0,norm-.88)*.20
        return cy,z,width
    def pos(x,f,h=.057):
        cy,z,w=station(x)
        return (x,cy+w*chord*f,z+(min(1,.1+w*1.08))*h)
    prev=None
    for norm,w in [(-a,b) for a,b in reversed(sections[1:])]+sections:
        x=span*norm
        ring=[add(pos(x,f,h)) for f,h in yz]
        if prev:
            mid=abs((x+last)*.5/span)
            def wingmat(j):
                if .645<mid<.681 or .746<mid<.77: return WHITE
                if .681<mid<.712: return GOLD
                if mid>.712:
                    if j in (8,12): return WHITE
                    return JAM if j in (9,10,11) else RED
                if j in (0,1,5,6): return HONEY
                if j in (7,13): return WHITE
                if j in (8,12): return JAM
                if j==10: return MAPLE
                return MAPLE
            connect(prev,ring,wingmat)
        else: cap(ring,RED,True)
        prev=ring; last=x
    cap(prev,RED)
    for sign in [-1,1]:
        # Flat-topped wafer surface with bevelled crossed ridges.
        for d in [-1,1]:
            xclip=span*.645
            for i in range(-2,13):
                mid=i*.119
                a=max(.0,mid-.215); b=min(xclip,mid+.215)
                if b-a<.016: continue
                f0=(a-mid)/.215*.316*d
                f1=(b-mid)/.215*.316*d
                A,B=V(pos(sign*a,f0)),V(pos(sign*b,f1))
                u=(B-A).cross(V((0,0,1))).normalized()*.014
                v=V((0,0,.009))
                ra=[add(A+u),add(A+v),add(A-u)]
                rb=[add(B+u),add(B+v),add(B-u)]
                connect(ra,rb,HONEY,True,False,False)
        if top:
            # Icing compass badge on the scarlet tip.
            bx=.879*sign*span
            center=V(pos(bx,0,.059))
            along=V((sign*.137,-.008,.006))
            across=V((0,.183,0))
            badge(center,along,across,(0,0,.011),WHITE)
            badge(center+V((0,0,.012)),along*.50,across*.50,(0,0,.008),GOLD)
            bead(pos(sign*span*.993,0,.026),(.028,.045,.023),AZURE if sign>0 else PINK,8,4)
        # Scalloped, piped vanilla cookie edges, with occasional little drops.
        # Form a smooth variable-height skirt that wraps over the trailing edge.
        icing=[]
        for i in range(55):
            t=i/54
            x=sign*span*(.645*t)
            phase=(8.5*t+.07)*tau
            curl=(.5+.5*cos(phase))**1.8
            extra=(.003+.006*max(.0,sin(t*13)))*curl
            tip=.032+.043*curl+extra
            cy,z,w=station(x)
            cross=[(-.414+.048*curl,.047),(-.444+.035*curl,.052),
                (-.476,.045),(-.503,.024),(-.509,.008),
                (-.502,.021-tip),(-.488,.024-tip),(-.46,.038-tip)]
            ring=[add(pos(x,y,h)) for y,h in cross]
            if icing: connect(icing[-1],ring,WHITE,sign<0,True,False)
            icing.append(ring)
        # Icing along the leading edge catches the sun in a bank.
        line([pos(sign*span*n,.474,.034) for n in [0,.33,.55,.645]],.012,WHITE,5)
waffle_wing(1.80,.50,.459,.72,True)
waffle_wing(1.64,.016,-.184,.663,False)

# Cabane, landing gear and bronze-tipped exhausts.
for sign in [-1,1]:
    for a,b,c,d in [
        ((1.119,-.248,-.093),(1.271,.207,.463),.026,RED),
        ((1.119,.135,-.093),(1.271,.622,.463),.026,RED),
        ((1.119,.135,-.093),(1.271,.207,.463),.019,GOLD),
        ((.27,.055,.11),(.457,.211,.462),.024,COCOA),
        ((.274,.545,.12),(.458,.70,.462),.024,COCOA),
        ((.17,.55,-.164),(.444,.326,-.494),.033,COCOA),
        ((.142,-.175,-.146),(.444,.326,-.494),.028,COCOA),
    ]:
        a=V((a[0]*sign,*a[1:]))
        b=V((b[0]*sign,*b[1:]))
        rod(a,b,c,d,8,seal=False)
        rod(a,a.lerp(b,.11),c*1.22,GOLD,8)
        rod(b,b.lerp(a,.11),c*1.22,GOLD,8)
    for j in range(3):
        yy=.53+j*.117
        a=V((.31*sign,yy,.108))
        b=V((.391*sign,yy,.117))
        c=V(((.43+.008*j)*sign,yy-.08,.13))
        line([a,b,c],.038,COCOA,8)
        rod(c.lerp(b,.21),c,.043,GOLD,8,.048)
        rod(c,c+(c-b).normalized()*.003,.037,BLACK,8)
    def wheel(x): return V((x*sign,.326,-.49))
    for a,b,r1,r2,m in [
        (.394,.412,.145,.173,BLACK),(.412,.491,.173,.173,BLACK),
        (.491,.511,.173,.145,BLACK),(.51,.522,.129,.124,WHITE),
        (.521,.535,.099,.099,RED),(.535,.554,.062,.048,GOLD),
        (.553,.565,.026,.019,COCOA)]:
        rod(wheel(a),wheel(b),r1,m,14,end=r2)
    # Small brass fasteners forward of the cockpit.
    for j in range(4):
        y=.339+j*.103
        bead((sign*.36,y,-.048),(.009,.014,.014),GOLD,6,4)
rod((-.48,.326,-.49),(.48,.326,-.49),.038,GOLD,10)

# An oval vertical fin with piped icing and the north star.
fin=[(-.823,.141),(-.885,.241),(-.99,.44),(-1.063,.537),(-1.171,.608),
     (-1.273,.62),(-1.35,.588),(-1.39,.527),(-1.431,.286),(-1.404,.162),(-1.327,.099)]
fin_c=V((-1.192,.329))
prev=None
for xx,ss in [(-.042,.88),(-.036,.96),(-.022,1),(.022,1),(.036,.96),(.042,.88)]:
    ring=[add((xx,*(fin_c+(V(p)-fin_c)*ss))) for p in fin]
    if prev: connect(prev,ring,RED if abs(xx)>.023 else JAM)
    else: cap(ring,RED,True)
    prev=ring
cap(prev,RED)
line([(.0,y,z+.002) for y,z in fin[:9]],.022,WHITE,6)
for sign in [-1,1]:
    badge((.043*sign,-1.208,.388),(0,.142,0),(0,0,.152),(.007*sign,0,0),WHITE)
    badge((.051*sign,-1.208,.388),(0,.071,0),(0,0,.076),(.006*sign,0,0),GOLD)
    # Horizontal stabilizers.
    tail=[(.00,-1.064,.518),(.278,-1.102,.436),(.422,-1.15,.377),(.454,-1.168,.356),
          (.506,-1.179,.325),(.537,-1.18,.306),(.57,-1.184,.279),
          (.61,-1.184,.233),(.646,-1.192,.15),(.664,-1.196,.081),(.668,-1.197,.018)]
    prev=None
    for i,(x,y,d) in enumerate(tail):
        ring=[add((x*sign,y+d*cos(t*tau/10)*.5,.118+.034*x+.039*sin(t*tau/10)*min(1,d*6))) for t in range(10)]
        if prev: connect(prev,ring,WHITE if i in [4,6] else GOLD if i==5 else RED,sign<0)
        else: cap(ring,RED,sign>0)
        prev=ring
    cap(prev,RED,sign<0)
    line([(x*sign,y-d*.459,.109+.032*x) for x,y,d in tail[:7]],.012,WHITE,5)
# Aft light and a little tail roller.
spinner([(-1.45,.027),(-1.431,.047),(-1.402,.049),(-1.39,.039)],12,GOLD,location=(0,0,.119))
bead((0,-1.444,.119),(.031,.034,.032),PINK,8,4)
rod((0,-1.045,.023),(0,-1.19,-.146),.02,GOLD)
rod((-.036,-1.19,-.146),(.036,-1.19,-.146),.074,BLACK,12)
rod((-.041,-1.19,-.146),(.041,-1.19,-.146),.037,GOLD,12)

plane=mesh('Berry Express')
# Local spin axis. Propeller export must keep a zero world transform.
for s in [-1,1]:
    blade=[(.065,.0,.049),(.113,.011,.039),(.234,.037,.058),(.392,.042,.084),
           (.438,.037,.078),(.466,.031,.072),(.503,.024,.064),(.526,.021,.058),
           (.558,.013,.045),(.574,.008,.024),(.578,.006,.006)]
    prev=None
    for i,(r,skew,w) in enumerate(blade):
        ring=[]
        for j in range(8):
            t=tau*j/8
            x=cos(t)*w
            y=sin(t)*min(w*.5,.014)-x*(.41-r*.35)
            ring.append(add((s*(x+skew),y,s*r)))
        if prev: connect(prev,ring,[COCOA,COCOA,COCOA,COCOA,GOLD,WHITE,RED,WHITE,RED,RED,RED][i])
        else: cap(ring,COCOA,True)
        prev=ring
    cap(prev,RED)
spinner([(-.028,.099),(-.016,.117),(.019,.117),(.046,.112),(.058,.094)],18,GOLD)
spinner([(.052,.095),(.086,.081),(.113,.054),(.121,.019)],16,RED)
bead((.0,.12,0),(.022,.014,.022),GOLD,8,4)
prop=mesh('Toffee propeller')

def export(obj,filename):
    for ob in scene.objects: ob.select_set(False)
    bpy.context.view_layer.objects.active=obj
    obj.select_set(True)
    path=OUT/(filename+'.glb')
    bpy.ops.export_scene.gltf(filepath=str(path), use_selection=True,
        export_format='GLB', export_texcoords=False, export_normals=True,
        export_animations=False, export_yup=True, export_tangents=False, export_materials='EXPORT')
    f=path.read_bytes()
    magic,version,length,s,chunk=struct.unpack_from('<4sIIII',f)
    assert magic==b'glTF' and version==2 and length==len(f) and chunk==0x4e4f534a
    g=json.loads(f[20:20+s])
    assert len(g['nodes'])==len(g['meshes'])==1
    assert not any(k in g['nodes'][0] for k in ('translation','rotation','scale','matrix'))
    assert 'images' not in g
    primitives=g['meshes'][0]['primitives']
    pos=[g['accessors'][prim['attributes']['POSITION']] for prim in primitives]
    lo=[min(a['min'][i] for a in pos) for i in range(3)]
    hi=[max(a['max'][i] for a in pos) for i in range(3)]
    tris=sum(g['accessors'][prim['indices']]['count']//3 for prim in primitives)
    print(filename, 'bytes',len(f),'primitives',len(primitives),'tris',tris,'bbox',lo,hi)

export(plane,'glider')
export(prop,'propeller')
prop.location=(0,1.25,0)
prop.rotation_euler[1]=radians(34)
if '--blend' in args:
    bpy.ops.wm.save_as_mainfile(filepath=str(OUT/'glider.blend'))
if '--preview' in args:
    # Deliberately render the exported assets after a fresh import.
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene=bpy.context.scene
    for file in ['glider','propeller']:
        bpy.ops.import_scene.gltf(filepath=str(OUT/(file+'.glb')))
        obj=bpy.context.selected_objects[0]
        assert obj.type == 'MESH'
        if file == 'propeller':
            obj.location=(0,1.25,0)
            obj.rotation_mode="XYZ"
            obj.rotation_euler[1]=radians(34)
        else:
            assert abs(obj.dimensions.x - 3.631) < .01
        print('Round trip',file,tuple(obj.dimensions))
    world=bpy.data.worlds.new('Steel blue')
    scene.world=world
    world.use_nodes=True
    bg=world.node_tree.nodes.get('Background')
    bg.inputs[0].default_value=rgba('BDD8E0')
    bg.inputs[1].default_value=.61
    scene.render.engine='CYCLES'
    scene.cycles.samples=8
    scene.cycles.max_bounces=3
    scene.cycles.use_denoising=True
    scene.render.resolution_percentage=100
    scene.render.resolution_x=930
    scene.render.resolution_y=640
    scene.render.image_settings.file_format='PNG'
    scene.view_settings.view_transform='AgX'
    scene.view_settings.look='AgX - Medium High Contrast'
    def point(ob,loc):
        ob.location=V(loc)
        ob.rotation_euler=(V((0,0,.01))-ob.location).to_track_quat('-Z','Y').to_euler()
    for loc,energy,size,col in [((-3,2,5),640,4,'FFE8C6'),((2,-3,4),360,3,'FFEED5'),((2,3,3),180,3,'BEDBF9')]:
        lamp=bpy.data.lights.new('Softbox','AREA')
        lamp.energy=energy
        lamp.size=size
        lamp.color=rgba(col)[:3]
        ob=bpy.data.objects.new('Softbox',lamp)
        scene.collection.objects.link(ob)
        point(ob,loc)
    cam=bpy.data.cameras.new('Preview')
    cam.type='ORTHO'
    cam.ortho_scale=4.36
    camera=bpy.data.objects.new('Preview',cam)
    scene.collection.objects.link(camera)
    scene.camera=camera
    for name,where in [('front',(3.22,4.98,2.42)),('chase',(-1.2,-5.8,3.08))]:
        point(camera,where)
        scene.render.filepath=str(OUT/(name+'.png'))
        bpy.ops.render.render(write_still=True)
