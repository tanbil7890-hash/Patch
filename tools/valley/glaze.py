"""Glaze & the Bonbon Motor. Original candy airships for Patch.
Blender background mode, no texture files or third-party dependencies:
  blender -b --factory-startup -t 2 --python glaze.py -- --preview --blend
GLB +Y is up. Glaze faces +Z. Pod faces -Z, with mount (0,.275,0),
and the projecting peppermint beam located at (0,0,-.43).
"""
import argparse
import math
from math import cos, sin, pi, tau
from pathlib import Path
import random
import sys

import bpy
from mathutils import Vector as V

parser = argparse.ArgumentParser()
parser.add_argument("--out", type=Path, default=Path(__file__).resolve().parent)
parser.add_argument("--preview", action="store_true")
parser.add_argument("--blend", action="store_true")
args = parser.parse_args(sys.argv[sys.argv.index("--")+1:] if "--" in sys.argv else [])
out = args.out.resolve()
out.mkdir(parents=True, exist_ok=True)
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
rng = random.Random(273)
UP = V((0, 0, 1))
R = V((1, 0, 0))
FRONT = V((0, -1, 0))



def rgb(hexstr):
    v = [int(hexstr[i:i+2], 16)/255 for i in [0,2,4]]
    return tuple(x/12.92 if x<=.04045 else ((x+.055)/1.055)**2.4 for x in v)


def shader(name, color, rough=.74, metal=0, glow=0):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    color = (*rgb(color),1)
    mat.diffuse_color = color
    bs = mat.node_tree.nodes.get("Principled BSDF")
    bs.inputs['Base Color'].default_value = color
    bs.inputs['Roughness'].default_value = rough
    bs.inputs['Metallic'].default_value = metal
    if glow:
        bs.inputs['Emission Color'].default_value = color
        bs.inputs['Emission Strength'].default_value = glow
    return mat


berry  = shader("Fuchsia punch", "ED326E",.35)
pink   = shader("Strawberry icing", "FF6693",.33)
light  = shader("Rosewater", "FFB6B9",.40)
syrup  = shader("Dark mulberry", "821945",.35)
red    = shader("Cherry drop", "E52142",.28)
dough  = shader("Honey donut", "E7A04B",.64)
toast  = shader("Cruller", "B46432",.69)
cocoa  = shader("Dark chocolate","552139",.54)
mint   = shader("Mint candy","43DED0",.33)
sea    = shader("Mint leaf","086F7A",.51)
gold   = shader("Toffee gold","FFB52C",.38)
cream  = shader("Swiss cream","FFF6D8",.46)
shell  = shader("Mulberry crystal","301545",.17,.18)
visor  = shader("Black cherry","1A1034",.21,.16)
plum   = shader("Grape jam","592565",.34)
honey  = shader("Candied rind","FF8A09",.26,0,.43)
lemon  = shader("Lemon light","FFDF27",.23,0,1.52)
glow   = shader("Plasma jelly","38FFE5",.26,0,1.68)
shine  = shader("Sugar glints","FFF7C6",.22,0,.56)
verts, faces, slots, smooth = [], [], [], []
models = {}

def pt(p):
    verts.append(tuple(p))
    return len(verts)-1


def face(indices, material, soft=False):
    faces.append(tuple(indices))
    slots.append(material)
    smooth.append(soft)


def finish(name):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    # Group different surface colors into a small number of draw calls.
    # Glossy visor, emissive luminaires and baked dough have distinct finishes.
    colors = mesh.color_attributes.new(name="SugarPalette", type="FLOAT_COLOR", domain="CORNER")
    matte = shader(name+" / biscuit", "FFFFFF", .65)
    satin = shader(name+" / candy", "FFFFFF", .345)
    glass = shader(name+" / visor", "FFFFFF", .175, .20)
    for base in (matte, satin, glass):
        graph=base.node_tree
        node=graph.nodes.new("ShaderNodeVertexColor")
        node.layer_name=colors.name
        node.location=(-500,400)
        graph.links.new(node.outputs["Color"],graph.nodes.get("Principled BSDF").inputs["Base Color"])
    def group(mat):
        if mat in (lemon,glow,shine,honey):
            return mat
        if mat in (toast,dough,cocoa):
            return matte
        if mat in (visor,shell):
            return glass
        return satin
    palette=list(dict.fromkeys(group(c) for c in slots))
    for mat in palette:
        mesh.materials.append(mat)
    for poly, mat, soft in zip(mesh.polygons, slots, smooth):
        poly.use_smooth=soft
        poly.material_index=palette.index(group(mat))
        for loop in poly.loop_indices:
            colors.data[loop].color=mat.diffuse_color if group(mat)!=mat else (1,1,1,1)
    mesh.update()
    mesh.calc_loop_triangles()
    obj = bpy.data.objects.new(name, mesh)
    scene.collection.objects.link(obj)
    bpy.context.view_layer.update()
    bpy.ops.object.select_all(action='DESELECT')
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    path = out / (name+".glb")
    bpy.ops.export_scene.gltf(filepath=str(path), export_format='GLB', use_selection=True,
        export_yup=True, export_cameras=False, export_lights=False, export_animations=False,
        export_texcoords=False, export_normals=True, export_materials='EXPORT')
    print(name, len(verts), "vertices", len(mesh.loop_triangles), "triangles", len(palette),
          "materials", tuple(round(a,3) for a in obj.dimensions), path.stat().st_size, "bytes")
    models[name] = obj
    for L in [verts, faces, slots, smooth]:
        L.clear()


def bridge(low, high, mat, soft=True, wrap=True):
    n = len(low)
    for i in range(n - int(not wrap)):
        j=(i+1)%n
        c = mat(i) if callable(mat) else mat
        face([low[i],low[j],high[j],high[i]],c,soft)


def lathe(profile, mat, n=32, f=None, cap=True, soft=True, start=0):
    """Contours are (radius, height[, offset x, offset y]). Optional angular sculpt."""
    ring = None
    for k, p in enumerate(profile):
        r,z=p[:2]
        x,y = p[2:4] if len(p)>2 else (0.,0.)
        nxt=[]
        for i in range(n):
            a=tau*i/n+start
            rr,zz = f(k,a,r,z) if f else (r,z)
            nxt.append(pt((x+rr*sin(a),y-rr*cos(a),zz)))
        if not ring and cap: face(nxt[::-1],mat[0] if isinstance(mat,list) else mat)
        if ring:
            bridge(ring,nxt,mat[k-1] if isinstance(mat,list) else mat,soft)
        ring=nxt
    if cap: face(ring,mat[-1] if isinstance(mat,list) else mat)


def bead(p, rad, mat, n=8, steps=5):
    center=V(p)
    s=V((rad,)*3 if isinstance(rad,(float,int)) else rad)
    prev=None
    first=pt(center-V((0,0,s.z)))
    last=pt(center+V((0,0,s.z)))
    for j in range(1,steps):
        a=pi*j/steps-pi/2
        ring=[pt(center+V((s.x*cos(a)*cos(tau*i/n),s.y*cos(a)*sin(tau*i/n),s.z*sin(a)))) for i in range(n)]
        if prev is None:
            for i in range(n):face([first,ring[(i+1)%n],ring[i]],mat,True)
        else:bridge(prev,ring,mat)
        prev=ring
    for i in range(n):face([last,prev[i],prev[(i+1)%n]],mat,True)


def tube(points,rad,mat,n=6,guide=None,closed=False,soft=True):
    points=list(map(V,points))
    last=None
    first=None
    u=V(guide) if guide is not None else None
    N=len(points)
    for i,p in enumerate(points):
        pa=points[(i-1)%N] if (closed or i) else p
        pb=points[(i+1)%N] if (closed or i<N-1) else p
        tangent=(pb-pa).normalized()
        if u is None:u=UP if abs(tangent.z)<.9 else R
        u=(u-tangent*u.dot(tangent)).normalized()
        v=tangent.cross(u)
        r=rad[i] if isinstance(rad,list) else rad
        ring=[pt(p+r*(u*cos(tau*j/n)+v*sin(tau*j/n))) for j in range(n)]
        if last is not None:bridge(last,ring,mat,soft)
        else:first=ring
        last=ring
    if closed:bridge(last,first,mat,soft)
    else:
        face(first[::-1],mat)
        face(last,mat)


def hoop(center, rad, thickness, mat, n=32, axis1=R, axis2=V((0,1,0)), cross=5):
    c=V(center)
    tube([c + rad*(axis1*cos(tau*i/n) + axis2*sin(tau*i/n)) for i in range(n)],
         thickness,mat,cross,guide=axis1.cross(axis2),closed=True)


def extrude(coords, depth, mat, transform):
    """Local outline in the x-z plane, mapped to custom plane/frame."""
    if sum(x1*z2-x2*z1 for (x1,z1),(x2,z2) in zip(coords,coords[1:]+coords[:1]))<0:
        coords=coords[::-1]
    front=[pt(transform(x,-depth*.5,z)) for x,z in coords]
    back=[pt(transform(x,depth*.5,z)) for x,z in coords]
    face(front,mat)
    face(back[::-1],mat)
    for i in range(len(front)):
        j=(i+1)%len(front)
        face([front[i],back[i],back[j],front[j]],mat)


def rect(x1,z1,x2,z2,depth,mat,transform):
    extrude([(x1,z1),(x2,z1),(x2,z2),(x1,z2)],depth,mat,transform)


def radial(a):
    return V((sin(a),-cos(a),0.))



def piped(points,rad,mat,n=6):
    """Soft ends on a piped candy strand."""
    path=list(map(V,points))
    a=(path[1]-path[0]).normalized()
    b=(path[-1]-path[-2]).normalized()
    tube([path[0]-.74*rad*a]+path+[path[-1]+.74*rad*b],
         [rad*.56]+[rad]*len(path)+[rad*.56],mat,n)


def glaze():
    # Cruller hull. Twist the deeply fluted shell to catch the light from below.
    profile=[(.27,-.760),(.46,-.733),(.72,-.674),(1.019,-.615),
             (1.240,-.55),(1.405,-.481),(1.493,-.392),(1.524,-.268),
             (1.525,-.174),(1.476,-.084),(1.267,.002),(.82,-.020),(.595,-.143)]
    def flute(i,a,r,z):
        w=cos(28*a+.77*i)
        ampl=.5-.5*cos(pi*min(i,4)/4)
        return r+.033*ampl*w,z-.030*ampl*w
    lathe(profile,[cocoa,toast,cocoa,toast,dough,dough,dough,toast,dough,dough,
                   toast,cocoa],84,flute)
    # Lower saucer, a dessert plate of dark syrup with illuminated mint dots.
    lathe([(.333,-.787),(.507,-.767),(.78,-.693),(.95,-.617),(.94,-.57)], 
          [visor,plum,shell,syrup],44)
    hoop((0,0,-.682),.776,.031,gold,44,cross=5)
    for i in range(16):
        a=tau*i/16
        pos=radial(a)*.62-UP*.741
        bead(pos,(.059,.059,.041),glow if i%2==0 else cream,7,4)
    # Piping tip. Concentric jam rings give the sweet nozzle a wide silhouette.
    def rib(k,a,r,z):
        return r+.018*cos(12*a+.4*k),z
    lathe([(.17,-1.078),(.209,-1.061),(.226,-1.001),(.300,-.932),
            (.352,-.884),(.324,-.837),(.372,-.788),(.318,-.728)],
          [berry,cream,cream,light,cream,cream,pink],48,rib)
    hoop((0,0,-1.045),.194,.036,syrup,24)
    bead((0,0,-1.053),(.155,.155,.089),glow,16,6)
    # A cap of deep pink raspberry icing with a piped white leading edge.
    ndrip=16
    def drip(a):
        x=(.5+.5*cos(ndrip*a+.23*sin(5*a)))**1.83
        return x*(.16+.072*sin(a*7)+.052*cos(a*4))
    def schmear(k,a,r,z):
        m=drip(a)
        ratio=[.84,1.,.98,.98,.96,.83,.40,.072,0,0,0,0][k]
        return r+.009*sin(a*7+.45*k)-.040*m, z-ratio*m+.014*sin(4*a+.2)
    crust=[(1.465,-.205),(1.533,-.225),(1.572,-.201),(1.586,-.162),
           (1.574,-.131),(1.591,-.110),(1.561,-.065),(1.462,-.001),
           (1.279,.051),(1.133,.063),(.95,.010),(.805,-.053)]
    lathe(crust,[light,cream,cream,cream,berry,pink,pink,pink,pink,pink,berry],
          ndrip*6,schmear,cap=False)
    # Long and round sprinkles. Follow the surface slope so they never float free.
    candy=[cream,mint,gold,sea,cream,red,cream,cocoa]
    for i in range(48):
        a=(i+rng.uniform(.05,.5))*tau/48
        r=[1.071,1.349,1.456,1.247][i%4]+rng.uniform(-.039,.039)
        l=rng.uniform(.047,.074)
        c=candy[(i*5+rng.choice([1,0,3]))%len(candy)]
        t=rng.uniform(-1.36,1.36)
        tangent=V((cos(a),sin(a),0))
        d=(tangent*cos(t)+(radial(a)-UP*1.15*(r-1.19))*sin(t)).normalized()
        z=.070-.69*(r-1.187)**2+.013*sin(4*a+.2)
        center=radial(a)*r+UP*z
        if i%6==0:
            bead(center,.048,c,7,4)
        else:
            piped([center-l*d,center+l*d],.0275,c,5)
    # Pink gold rim and the plump black-cherry flight helmet.
    hoop((0,0,.018),.929,.062,syrup,52,cross=7)
    hoop((0,0,.047),.922,.027,gold,50,cross=5)
    dome_scale=(.952,.894,.679)
    dome_center=V((0,-.047,.225))
    bead(dome_center,dome_scale,visor,44,18)
    # Slices of lemon candy are conformed to a curved visor. This prevents the
    # external lens mesh clipping through the berry at oblique camera angles.
    def visor_point(x,z,d=0):
        s=1-(x/dome_scale[0])**2-((z-dome_center.z)/dome_scale[2])**2
        return V((x,dome_center.y-dome_scale[1]*math.sqrt(max(.004,s))-d,z))
    def lens(outline, material, depth, side):
        cx=sum(x for x,z in outline)/len(outline)
        cz=sum(z for x,z in outline)/len(outline)
        prev=None
        for radius in [1,.66,.33]:
            ring=[pt(visor_point((cx+(x-cx)*radius)*side,cz+(z-cz)*radius,
                                 depth+.016*(1-radius**2))) for x,z in outline]
            if side==-1:ring.reverse()
            if prev is not None:bridge(prev,ring,material,True)
            prev=ring
        center=pt(visor_point(cx*side,cz,depth+.016))
        for j in range(len(prev)):face([prev[j],prev[(j+1)%len(prev)],center],material,True)
    def eye_shape(xs,zs):
        # An arced base and a steep slash at the top, like a lemon wedge.
        result=[]
        for j in range(13):
            t=j/12
            x=xs[0]+(xs[1]-xs[0])*t
            z=zs[0]+(zs[1]-zs[0])*t-.236*(sin(pi*t)**.75)
            result.append((x,z))
        for j in range(1,12):
            t=1-j/12
            result.append((xs[0]+(xs[1]-xs[0])*t,zs[0]+(zs[1]-zs[0])*t))
        return result
    for side in [-1,1]:
        wedge=eye_shape((.068,.707),(.305,.612))
        def scale(poly,q,z=0):
            return [(.387+(a-.387)*q,.334+(b-.334)*q+z) for a,b in poly]
        lens(scale(wedge,1.067,-.012),syrup,.012,side)
        lens(wedge,honey,.035,side)
        lens(scale(wedge,.859,.019),lemon,.062,side)
        # Small dark vertical irises keep the gaze focused at flight distance.
        lens([(.278,.32),(.315,.253),(.363,.321),(.38,.439),(.285,.391)],visor,.101,side)
        bead(visor_point(.325*side,.37,.117),(.021,.012,.026),shine,7,4)
        # The brow has a mulberry rim that kicks up at the temple.
        brow=[visor_point(side*(.072+.617*i/8),.355+.298*i/8,.076) for i in range(9)]
        tube(brow,[.011,.027,.035,.041,.047,.049,.046,.038,.024],plum,7)
        # Tinted caramel, like round candy goggle hinges.
        for u,v,r,mat in [(.838,.965,.229,syrup),(.963,1.007,.185,gold),(1.,1.053,.133,mint)]:
            tube([(side*u,0,.31),(side*v,0,.31)],r,mat,18)
        bead((1.053*side,0,.31),(.04,.091,.091),glow,8,4)
    # Icing cap on the dome, run back over the crown so it leaves the eyes clear.
    def cap_wave(k,a,r,z):
        h=(.5+.5*cos(10*a))**1.8
        return r,(z-(.026+.14*(.5-.5*cos(a)))*h*[.9,1,.54,.08,0,0,0][k])
    lathe([(.642,.708,0,-.047),(.738,.689,0,-.047),(.746,.745,0,-.047),
           (.676,.805,0,-.047),(.472,.897,0,-.047),(.31,.933,0,-.047),
           (.02,.957,-.069,-.022)],[syrup,cream,cream,berry,pink,pink],60,cap_wave,False)
    # Swept antenna with a cherry bulb and sugar glint.
    tube([(-.075,-.022,.901),(-.075,-.022,.996)],.134,gold,14)
    path=[(-.075-.242*t*t,-.022+.063*t,.968+.366*t) for t in [i/7 for i in range(8)]]
    tube(path,[.039-.017*j/7 for j in range(8)],shell,8)
    bead(path[-1],.127,red,16,8)
    bead(V(path[-1])+V((-.036,-.095,.061)),(.038,.022,.037),shine,8,4)
    # Center the full bounding volume. The origin remains on the spin axis.
    mid=(min(v[2] for v in verts)+max(v[2] for v in verts))/2
    sx=3.2/(max(v[0] for v in verts)-min(v[0] for v in verts))
    verts[:]=[(x*sx,y*sx,z-mid) for x,y,z in verts]
    print("GLB downward confection beam origin", (0,round(-1.153-mid,4),0))
    finish("glaze")


def pod():
    # +Y in Blender exports as -Z in the game. Rounded gumdrop reserve and
    # peppermint collar at the nose make this read as a toy confection.
    def axis(distance):
        return V((0,distance,0))
    def ring(distance,r,w,mat,n=18):
        hoop(axis(distance),r,w,mat,n,R,UP,cross=5)
    bead(axis(-.177),(.230,.244,.230),sea,20,9)
    ring(-.257,.212,.014,cream)
    bead(axis(-.348),(.15,.071,.15),mint,12,6)
    bead(axis(-.394),(.091,.028,.091),glow,10,4)
    # Piped sugar mini-turbine. Twist the stripes in a broad peppermints swirl.
    profile=[(-.19,.224),(-.126,.244),(-.049,.250),(.030,.244),(.105,.224),
             (.165,.201),(.218,.174),(.250,.153)]
    prev=None
    for j,(y,r) in enumerate(profile):
        row=[]
        for i in range(48):
            angle=i*tau/48+.145*j
            rr=r+.0025*sin(angle*8-.7*j)
            row.append(pt((rr*cos(angle),y,-rr*sin(angle))))
        if prev:bridge(prev,row,lambda i:cream if i%6<3 else red,True)
        prev=row
    ring(-.167,.228,.021,gold)
    ring(.206,.175,.030,sea)
    ring(.241,.16,.019,gold)
    # Star-shaped blossom surrounding the glowing gumball.
    for i in range(9):
        a=tau*i/9
        bead((.108*sin(a),.302,.108*cos(a)),(.054,.095,.054),cream if i%3 else mint,7,4)
    bead(axis(.319),(.107,.102,.107),glow,14,6)
    # Sugar wafer saddle ends exactly at the attachment point.
    extrude([(-.121,.178),(.121,.178),(.121,.231),(.087,.275),
             (-.087,.275),(-.121,.231)],.180,sea,lambda x,y,z:V((x,y,z)))
    for side in [-1,1]:
        tube([(.119*side,0,.226),(.131*side,0,.226)],.037,gold,8)
    finish("pod")


def preview():
    villain=models["glaze"]
    villain.location=V((-.48,-.10,.47))
    item=models["pod"]
    item.location=V((1.23,-1.355,-.585))
    item.scale=(1.68,)*3
    item.rotation_euler=(.20,.07,-2.205)
    # Preview-only floor, lights, and camera are created after GLB export.
    bpy.ops.mesh.primitive_plane_add(size=1000,location=(0,0,-1.17))
    floor=bpy.context.object
    floor.name="Preview floor"
    floor.data.materials.append(shader("Rose sherbet paper","ADCACD"))
    scene.world=bpy.data.worlds.new("Cream sky")
    scene.world.use_nodes=True
    scene.world.node_tree.nodes["Background"].inputs['Color'].default_value=(.65,.80,1.,1.)
    scene.world.node_tree.nodes["Background"].inputs['Strength'].default_value=.61
    def light(name,position,power,extent,tint):
        data=bpy.data.lights.new(name,"AREA")
        data.energy=power
        data.shape="DISK"
        data.size=extent
        data.color=tint
        obj=bpy.data.objects.new(name,data)
        scene.collection.objects.link(obj)
        obj.location=position
        obj.rotation_euler=(V((0,0,.25))-obj.location).to_track_quat('-Z','Y').to_euler()
    light("Honey key",(-3,-4,6),360,3,(1,.79,.55))
    light("Mint bounce",(4,-4,2),128,3,(.66,.84,1))
    light("Meringue rim",(4,4,4),550,4,(1,.885,.665))
    cam=bpy.data.cameras.new("Portrait")
    obj=bpy.data.objects.new("Portrait",cam)
    scene.collection.objects.link(obj)
    center=V((0,-.25,.19))
    obj.location=center+V((4.5,-18,3.12))
    obj.rotation_euler=(center-obj.location).to_track_quat('-Z','Y').to_euler()
    cam.type='ORTHO'
    cam.ortho_scale=5.12
    scene.camera=obj
    scene.render.engine='CYCLES'
    scene.cycles.device='CPU'
    scene.cycles.samples=8
    scene.cycles.use_denoising=True
    scene.render.threads_mode='FIXED'
    scene.render.threads=2
    scene.render.resolution_x=1050
    scene.render.resolution_y=780
    scene.render.resolution_percentage=100
    scene.render.image_settings.file_format='PNG'
    scene.view_settings.view_transform='AgX'
    scene.view_settings.look='AgX - Medium High Contrast'
    scene.render.filepath=str(out/"glaze-preview.png")
    if args.blend:
        bpy.ops.wm.save_as_mainfile(filepath=str(out/"glaze.blend"))
    if args.preview:
        bpy.ops.render.render(write_still=True)


glaze()
pod()
if args.preview or args.blend:
    preview()
