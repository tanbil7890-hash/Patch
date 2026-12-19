"""The Cherry Post. A six-metre, Y-up, self-contained glTF balloon.

Blender 5.3+ -b -t 2 --factory-startup --python-exit-code 1 -P balloon.py
Optional arguments after -- are --preview, --blend and --out=<directory>.
"""
from math import sin, cos, tau, pi, sqrt
from mathutils import Vector as V
from pathlib import Path
import bpy, struct, json, sys

args = sys.argv[sys.argv.index('--')+1:] if '--' in sys.argv else []
OUT = Path(next((s[6:] for s in args if s.startswith('--out=')),Path(__file__).resolve().parent))
OUT.mkdir(exist_ok=True,parents=True)
bpy.ops.wm.read_factory_settings(use_empty=True)
scene=bpy.context.scene

def rgba(h):
    def linear(i):
        c=int(h[i:i+2],16)/255
        return c/12.92 if c<=.04045 else ((c+.055)/1.055)**2.4
    return (*[linear(i) for i in (0,2,4)],1.0)
def material(name,h,r=.43,metal=.0):
    m=bpy.data.materials.new(name)
    m.use_nodes=True
    m.diffuse_color=rgba(h)
    m.roughness=r
    m.metallic=metal
    node=m.node_tree.nodes.get('Principled BSDF')
    node.inputs['Base Color'].default_value=m.diffuse_color
    node.inputs['Roughness'].default_value=r
    node.inputs['Metallic'].default_value=metal
    return m
strawberry=material('Strawberry silk','DE2245',.35)
coral=material('Watermelon silk','F24045',.36)
cherry=material('Glazed cherry','AE1139',.22)
vanilla=material('Vanilla','FFE6A3')
cream=material('Chantilly','FFF3DC')
gold=material('Spun brass','F5B744',.3,.48)
brown=material('Cocoa','512233')
maple=material('Caramel','B15C26',.58)
biscuit=material('Warm waffle','F09B3C',.52)
teal=material('Seaglass','078088',.31)
mint=material('Mint','38C3AE',.42)

verts,polys,colors,soft=[],[],[],[]
def pt(p):
    verts.append(tuple(p))
    return len(verts)-1
def face(poly,col,smooth=True):
    polys.append(list(poly))
    colors.append(col)
    soft.append(smooth)
def bridge(a,b,mat,s=True,closed=True):
    n=len(a)
    assert n==len(b)
    for i in range(n-int(not closed)):
        j=(i+1)%n
        face([a[i],a[j],b[j],b[i]], mat(i) if callable(mat) else mat,s)
def pos(angle,r,z):
    return V((r*cos(angle),r*sin(angle),z))
def lathe(rings,n,material,offset=(0,0,0),phase=0,seal=True,smooth=True):
    last=None
    for i,(r,z) in enumerate(rings):
        points=[pt(pos(phase+k*tau/n,r,z)+V(offset)) for k in range(n)]
        color=material(i) if callable(material) else material
        if not last and seal: face(points[::-1],color,False)
        if last: bridge(last,points,color,smooth)
        last=points
    if seal: face(last,color,False)
def tube(points,r,m,n=5):
    ps=list(map(V,points))
    prev=None
    for i,p in enumerate(ps):
        d=(ps[min(len(ps)-1,i+1)]-ps[max(0,i-1)]).normalized()
        if prev is None: u=d.cross(V((0,0,1)) if abs(d.z)<.8 else V((0,1,0))).normalized()
        else: u=(u-u.dot(d)*d).normalized()
        v=d.cross(u)
        ring=[pt(p+r*(u*cos(tau*i/n)+v*sin(tau*i/n))) for i in range(n)]
        if prev: bridge(prev,ring,m)
        else: face(ring[::-1],m,False)
        prev=ring
    face(prev,m,False)
def star(center,u,v,depth,color):
    c,u,v,w=map(V,(center,u,v,depth))
    tip=pt(c+w)
    edge=[pt(c+(u*cos(i*pi/4)+v*sin(i*pi/4))*(1 if i%2==0 else .421)) for i in range(8)]
    for i in range(8):
        f=[edge[i],edge[(i+1)%8],tip]
        face(f if u.cross(v).dot(w)>0 else f[::-1],color,False)

# Twelve puffy gores with curved seams. Sample the same profile for the frosting.
profile=[(1.35,.333),(1.49,.411),(1.75,.57),(2.05,.793),(2.42,1.10),(2.77,1.363),
         (3.08,1.552),(3.4,1.687),(3.70,1.751),(3.94,1.763),(4.18,1.734),
         (4.40,1.661),(4.60,1.551),(4.79,1.412),(4.98,1.213),(5.12,1.018),
         (5.24,.806),(5.34,.541),(5.398,.31),(5.42,.109)]
def radius(z):
    for (a,r),(b,s) in zip(profile,profile[1:]):
        if z<=b: return r+(s-r)*(z-a)/(b-a)
    return profile[-1][1]
def az(index,z): return tau*index/12+(z-3.7)*.168-.31
def skin(index,z,extra=0.):
    # Pinch at each seam to leave a soft vertical recess in the silk.
    puff=1.-.054*(1.-sin((index%1)*pi))**2
    return pos(az(index,z),radius(z)*puff+extra,z)
def color(k):
    return [coral,vanilla,strawberry,cream][(k//6)%4]
prev=None
for i,(z,_) in enumerate(profile):
    ring=[pt(skin(j/6,z)) for j in range(72)]
    if prev: bridge(prev,ring,color)
    else: face(ring[::-1],brown,False)
    prev=ring
face(prev,cream,False)
# Two ruffled bands. Each follows the twisted panels rather than floating in front.
for base,swing,band,width in [(4.635,.195,cream,.082),(4.619,.195,gold,.027)]:
    prev=None
    for height,radial in [(0,.014),(.009,.036),(width,.031),(width+.004,.006)]:
        ring=[]
        for j in range(72):
            t=j/6
            z=base-swing*sin(t*pi)**2+height
            ring.append(pt(skin(t,z,radial)))
        if prev: bridge(prev,ring,band)
        prev=ring
# Ribbons and hand-cut star marks across the red silk.
for k in range(0,12,2):
    z=3.765
    # Conform the emblem to the changing radius in both directions.
    def patch(scale,depth,m):
        ring=[]
        for j in range(8):
            f=(1 if j%2==0 else .42)*scale
            x,h=cos(j*pi/4)*.295*f,sin(j*pi/4)*.372*f
            zz=z+h
            pt0=skin(k+.5+x/(tau*radius(zz)/12),zz,depth)
            ring.append(pt(pt0))
        t=pt(skin(k+.5,z,depth+.052*scale))
        for j in range(8): face([ring[j],ring[(j+1)%8],t],m,False)
    patch(1,.018,cream)
    patch(.535,.056,gold)
    # Small gold beads at the bottom of each badge.
    p=skin(k+.5,3.22,.012)
    lathe([(.018,-.044),(.046,-.013),(.046,.015),(.018,.045)],7,gold,offset=p)

# Topping, red cherry and a bent stem with a mint leaf.
prev=None
for i,(r,z) in enumerate([(.534,5.30),(.596,5.35),(.554,5.424),(.429,5.467),
                           (.398,5.487),(.326,5.536),(.243,5.558),(.137,5.583)]):
    ring=[]
    for j in range(36):
        angle=tau*j/36
        ring.append(pt(pos(angle,r*(1+.068*cos(angle*9-i*.65)),z+.018*sin(angle*9-i*.65))))
    if prev: bridge(prev,ring,cream)
    prev=ring
face(prev,cream)
lathe([(.132,5.493),(.178,5.532),(.22,5.60),(.231,5.684),(.205,5.771),(.146,5.83),
       (.071,5.848),(.032,5.833)],16,cherry)
tube([(0,0,5.802),(.025,0,5.91),(.092,.007,5.993),(.173,.025,6.03)],.022,brown,6)
leaf=[pt(v) for v in [(.044,.01,5.914),(-.08,-.06,6.022),(-.216,-.036,6.034),
                       (-.332,.036,6.011),(-.219,.083,5.941),(-.068,.115,5.907)]]
top=pt((-.133,.015,6.014)); under=pt((-.131,.015,5.96))
for k in range(6):
    j=(k+1)%6
    face([leaf[k],leaf[j],top],mint,False)
    face([leaf[j],leaf[k],under],teal,False)

# Gathered throat with folded brass trim.
lathe([(.22,1.005),(.272,1.026),(.334,1.103),(.352,1.365),(.417,1.482)],24,teal)
lathe([(.298,1.05),(.339,1.074),(.347,1.105),(.342,1.134)],24,gold)
lathe([(.354,1.34),(.411,1.385),(.433,1.444),(.428,1.485)],24,gold)
lathe([(.238,.904),(.251,.932),(.252,1.007),(.225,1.04)],12,brown)
lathe([(.258,.92),(.269,.944),(.262,.971)],12,biscuit)
# Waffle basket with a hollow rim and bevelled cross-hatching on all eight faces.
phase=pi/8
def basket_point(k,t,v):
    rad=.443+v*.060
    z=.051+.433*v
    a=phase+k*tau/8
    return pos(a,rad,z).lerp(pos(a+pi/4,rad,z),t)
lathe([(.391,0),(.434,.028),(.442,.049),(.502,.49),(.531,.53),(.502,.57),(.445,.56),
       (.414,.474),(.367,.128)],8,lambda i:maple if i<6 else brown,phase=phase,smooth=False)
for k in range(8):
    a=phase+k*tau/8
    out=pos(a+pi/8,1,0)
    for sense in [-1,1]:
        for intercept in [-.5,0,.5,1,1.5]:
            start=max(.04,-intercept)
            stop=min(.96,1-intercept)
            if start+.01>=stop: continue
            def xy(t):
                return basket_point(k,t if sense>0 else 1-t,intercept+t)
            x,y=xy(start),xy(stop)
            basis=(y-x).normalized().cross(out)*.014
            first=[pt(x+basis),pt(x+out*.014),pt(x-basis)]
            end=[pt(y+basis),pt(y+out*.014),pt(y-basis)]
            bridge(first[::-1],end[::-1],biscuit,False,False)
    tube([basket_point(k,0,0),basket_point(k,0,1)],.021,biscuit,5)
    if k%2==0:
        tube([pos(a,.496,.51),pos(a,.498,1.225),pos(a,.747,1.98),pos(a,.963,2.35)],.018,brown,5)
        tube([pos(a,.496,.514),pos(a,.497,.655)],.035,gold,6)
lathe([(.442,.01),(.457,.029),(.453,.071),(.443,.083)],8,gold,phase=phase,smooth=False)
lathe([(.504,.443),(.533,.469),(.538,.533),(.527,.561),(.491,.574),(.43,.555),
       (.437,.524)],8,teal,phase=phase,seal=False,smooth=False)
lathe([(.527,.516),(.541,.535),(.519,.557),(.496,.572),(.431,.564),(.42,.556)],8,gold,
      phase=phase,seal=False,smooth=False)

# A loose forked pennant on a little angled staff, visible in silhouette.
tube([(.305,.008,.506),(.636,.004,1.56),(.804,0,1.989)],.018,brown,6)
lathe([(.017,-.057),(.057,-.021),(.058,.019),(.017,.055)],8,gold,offset=(.804,0,1.99))
def flag_point(t,f):
    length=t-max(0,t-.80)*(1-abs(2*f-1))
    return V((.620+.16*f+1.266*length,
              .085*sin(t*8.0)-.033*f,.0+1.488+.435*f-.176*t+.066*sin(tau*t)))
sides=[]
for side in [-1,1]:
    ids=[[pt(flag_point(i/10,j/4)+V((0,.006*side,0))) for j in range(5)] for i in range(11)]
    sides.append(ids)
    for i in range(10):
        for j in range(4):
            col=teal if i>0 else gold
            if i==7: col=vanilla
            q=[ids[i+x][j+y] for x,y in [(0,0),(1,0),(1,1),(0,1)]]
            face(q if side<0 else q[::-1],col)
# Close the cloth edge so the swallowtail reads from either side.
perimeter=[(i,0) for i in range(10)]+[(10,j) for j in range(4)]
perimeter+=[(i,4) for i in range(10,0,-1)]+[(0,j) for j in range(4,0,-1)]
bridge(*[[ids[i][j] for i,j in perimeter] for ids in sides],teal,False)
for sign in [-1,1]:
    center=flag_point(.35,.5)+V((0,sign*.024,0))
    star(center,(.162,-.078,-.019),(.042,-.011,.156),(0,sign*.028,0),cream)

data=bpy.data.meshes.new('Cherry Post surfaces')
data.from_pydata(verts,[],polys)
materials=list(dict.fromkeys(colors))
for m in materials: data.materials.append(m)
for f,c,s in zip(data.polygons,colors,soft):
    f.material_index=materials.index(c)
    f.use_smooth=s
assert not data.validate(verbose=True)
data.update()
ob=bpy.data.objects.new('Cherry Post',data)
scene.collection.objects.link(ob)
bpy.context.view_layer.objects.active=ob
ob.select_set(True)
path=OUT/'balloon.glb'
bpy.ops.export_scene.gltf(filepath=str(path),use_selection=True,export_format='GLB',
    export_texcoords=False,export_normals=True,export_yup=True,export_animations=False)
stream=path.read_bytes()
magic,version,size,n,tag=struct.unpack_from('<4sIIII',stream)
assert magic==b'glTF' and version==2 and size==len(stream) and tag==0x4e4f534a
doc=json.loads(stream[20:20+n])
assert len(doc['nodes'])==1 and len(doc['meshes'])==1 and 'images' not in doc
prims=doc['meshes'][0]['primitives']
triangles=sum(doc['accessors'][prim['indices']]['count']//3 for prim in prims)
print('BALLOON',size,'bytes',triangles,'tris',len(prims),'materials')
if '--blend' in args: bpy.ops.wm.save_as_mainfile(filepath=str(OUT/'balloon.blend'))
if '--preview' in args:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene=bpy.context.scene
    bpy.ops.import_scene.gltf(filepath=str(path))
    ob=bpy.context.selected_objects[0]
    assert ob.type=='MESH' and 5.9<ob.dimensions.z<6.1
    print('Imported balloon',tuple(ob.dimensions),tuple(ob.location))
    world=bpy.data.worlds.new('Blue background')
    scene.world=world
    world.use_nodes=True
    bg=world.node_tree.nodes.get('Background')
    bg.inputs[0].default_value=rgba('A7CDDD')
    bg.inputs[1].default_value=.69
    scene.render.engine='CYCLES'
    scene.cycles.samples=8
    scene.cycles.max_bounces=3
    scene.cycles.use_denoising=True
    scene.render.resolution_x=620
    scene.render.resolution_y=880
    scene.render.resolution_percentage=100
    scene.render.image_settings.file_format='PNG'
    scene.view_settings.view_transform='AgX'
    scene.view_settings.look='AgX - Medium High Contrast'
    def aim(ob,loc):
        ob.location=V(loc)
        ob.rotation_euler=(V((.085,0,3.02))-ob.location).to_track_quat('-Z','Y').to_euler()
    for loc,energy,size,h in [((-4,-5,8),800,5,'FFF2DD'),((3,2,6),580,4,'FFE0BB'),((2,-4,2),140,4,'BEDBF9')]:
        lamp=bpy.data.lights.new('Softbox','AREA')
        lamp.energy=energy
        lamp.size=size
        lamp.color=rgba(h)[:3]
        ob=bpy.data.objects.new('Softbox',lamp)
        scene.collection.objects.link(ob)
        aim(ob,loc)
    cam=bpy.data.cameras.new('Preview')
    cam.type='ORTHO'
    cam.ortho_scale=6.78
    camera=bpy.data.objects.new('Preview',cam)
    scene.collection.objects.link(camera)
    scene.camera=camera
    aim(camera,(2.61,-9,4.61))
    scene.render.filepath=str(OUT/'balloon.png')
    bpy.ops.render.render(write_still=True)
