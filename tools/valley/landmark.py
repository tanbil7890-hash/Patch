"""Patch / Sugarwheel Mill. Original art built from baked profiles and spun sugar.
Regenerate with Blender 5.3 or newer, no additional packages or textures:
  blender -b --factory-startup -t 2 --python landmark.py -- --preview
Outputs are written beside this script unless --out <directory> is provided.
GLB +Z faces the street. Spin rotor.glb at (0, 8.6, 3.5) about GLB Z.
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
rng = random.Random(533)
UP = V((0, 0, 1))
R = V((1, 0, 0))
FRONT = V((0, -1, 0))
HUB = V((0, -3.5, 8.6))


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


vanilla = shader("Crème pâtissière", "FFEBBE", .65)
sugar = shader("Sugar peaks", "FFF7DE", .58)
crust = shader("Roast chestnut", "633332")
wood = shader("Cinnamon", "944B31")
cookie = shader("Treacle biscuit", "BF6A38")
wafer = shader("Baked wafer", "E5A152")
gold = shader("Honey brass", "F8B845", .31, .44)
glaze = shader("Cranberry glaze","CF3747",.32)
teal = shader("Glazed petrol", "145261",.51)
sea = shader("Lake tile", "227782",.5)
foam = shader("Salt mint", "65BEB0",.54)
lamp = shader("Molten amber light","FFB838",.36,0,1.1)
dark = shader("Forest shadow","103F49")
fir = shader("Fir needle","1E7064")
mint = shader("Mint frond","30A587")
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
    if name in ("tree", "cane"):
        # Repeated props use one material each. Per-corner color keeps sharp stripes
        # and icing boundaries even where adjacent faces share mesh vertices.
        colors = mesh.color_attributes.new(name="IcingPalette", type="FLOAT_COLOR", domain="CORNER")
        shared = shader("Mint and meringue" if name=="tree" else "Twisted sugar",
                        "FFFFFF", .63 if name=="tree" else .41)
        graph = shared.node_tree
        palette_node=graph.nodes.new("ShaderNodeVertexColor")
        palette_node.layer_name=colors.name
        palette_node.location=(-500,400)
        graph.links.new(palette_node.outputs["Color"],graph.nodes.get("Principled BSDF").inputs["Base Color"])
        palette=[shared]
        mesh.materials.append(shared)
        for poly, mat, soft in zip(mesh.polygons, slots, smooth):
            poly.use_smooth=soft
            for loop in poly.loop_indices:
                colors.data[loop].color=mat.diffuse_color
    else:
        palette = list(dict.fromkeys(slots))
        for m in palette:
            mesh.materials.append(m)
        for poly, mat, soft in zip(mesh.polygons, slots, smooth):
            poly.material_index = palette.index(mat)
            poly.use_smooth = soft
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


def frame(a,r,z=0.):
    origin=radial(a)*r+UP*z
    tangent=V((cos(a),sin(a),0.))
    return lambda x,y,h: origin+tangent*x-radial(a)*y+UP*h


def biscuit(r1,r2,a,b,z1,z2,mat,n=3):
    # Curved wedge with subtle bevels between the scored courses.
    rings=[]
    for z,rr in [(z1,r2-.025),(z1+.035,r2),(z2-.035,r2),(z2,r2-.025)]:
        row=[pt(radial(a+(b-a)*i/n)*rr+UP*z) for i in range(n+1)]
        row += [pt(radial(b)*r1+UP*z),pt(radial(a)*r1+UP*z)]
        if rings:bridge(rings[-1], row,mat,False)
        else:face(row[::-1],mat)
        rings.append(row)
    face(rings[-1],mat)


def drips(radius,z,n,thick,depth,mat=vanilla):
    def wax(k,a,r,h):
        s=(.5+.5*cos(n*a))**2
        melt=depth*s*(.83+.17*cos(3*a+.3))
        return r+.022*sin(n*a+.2), h-melt*[.75,1,.57,.09,0][k]
    lathe([(radius-.15,z),(radius,z-.045),(radius+.045,z+.04),
           (radius+.01,z+thick*.78),(radius-.12,z+thick)],mat,n*5,f=wax,cap=False)


def arch(w,h,n=9):
    return [(-w,0),(w,0)]+[(w*cos(pi*i/n),h-w+w*sin(pi*i/n)) for i in range(n+1)]


def window(angle,r,z,w,h,door=False):
    at=frame(angle,r,z)
    xf=lambda d:lambda x,y,h:at(x,y-d,h)
    extrude(arch(w+.14,h+.14),.28,crust,xf(.005))
    extrude(arch(w,h),.13,teal if door else lamp,xf(.13))
    tube([at(x,-.16,k) for x,k in arch(w+.07,h+.07)[1:]+[(-w-.07,0)]],.076,vanilla,6,FRONT if angle==0 else radial(angle))
    rect(-w-.22,-.11,w+.22,.05,.48,wood,xf(.05))
    rect(-w-.20,.016,w+.20,.095,.43,wafer,xf(.085))
    if door:
        for j in range(-2,3):
            x=j*w/3
            rect(x-.015,.09,x+.015,h-w+math.sqrt(max(w*w-x*x,0))-.05,.042,dark,xf(.194))
        for level in [.47,1.53]:
            rect(-w+.01,level-.052,-w+.42,level+.052,.07,gold,xf(.215))
        p=at(0,-.225,h-w-.02)
        tube([p,p+FRONT*.04],.31,lamp,20)
        hoop(p+FRONT*.055,.32,.063,gold,18,R,UP)
        tube([p+FRONT*.07-UP*.29,p+FRONT*.07+UP*.29],.033,crust,5)
        tube([p+FRONT*.07-R*.29,p+FRONT*.07+R*.29],.033,crust,5)
        bead(at(.47,-.32,.89),.098,gold)
        bead(at(0,-.195,h+.135),.14,glaze)
    else:
        rect(-.038,.03,.038,h,.07,wood,xf(.205))
        rect(-w,h-w-.045,w,h-w+.045,.08,wood,xf(.21))
        rect(-w,(h-w)*.49-.03,w,(h-w)*.49+.03,.06,wood,xf(.21))

def windmill():
    # Foundation, stairs, shortbread stoop.
    lathe([(2.83,0),(2.97,.1),(2.96,.38),(2.9,.43),(2.86,.46)], [crust,wood,wafer,wafer],40)
    for i in range(14):
        biscuit(2.74,2.99,tau*(i+.012)/14,tau*(i+.986)/14,.12,.45,
                [cookie,wood,cookie,wafer][i%4],2)
    for i in range(3):
        w=1.41-.13*i
        rect(-w,.02,w,.16*(i+1),.56,wood,frame(0,3.75-i*.39))
        rect(-w-.035,.12+.16*i,w+.035,.19+.16*i,.59,wafer,frame(0,3.75-i*.39))
    # Barrel wall and scattered flecks of overbaked sugar.
    lathe([(2.79,.35),(2.81,.68),(2.57,3.45),(2.43,4.21),(2.41,4.38)],
          [cookie, cookie,cookie,wood],40)
    for j in range(2):
        N=17
        for i in range(N):
            a=tau*(i+.5*(j%2)+.005)/N
            if min(abs(a+.16),abs(tau-a-.16))<.45: continue
            biscuit(2.60,2.86-.035*j,a,a+tau*.96/N,.48+.34*j,.79+.34*j,
                    [cookie,wafer,wood,cookie][(i*3+j)%4],2)
    for i in range(65):
        a=rng.uniform(0,tau)
        z=rng.uniform(1.15,3.5)
        w=rng.uniform(.09,.25)
        rect(-w,-.064,w,.064,.038,wafer if i%4==0 else wood,frame(a,2.865-.086*z,z))
    window(0,2.75,.43,.74,2.53,door=True)
    for i in range(1,8):
        window(i*tau/8,2.679,1.33,.429,1.54)
    # Radial trim with braced gallery piers.
    for j in range(12):
        a=tau*(j+.5)/12
        at=frame(a,2.54)
        tube([at(0,.01,3.02),at(0,-.47,3.86)],.093,crust,6)
        bead(at(0,-.12,3.28),.108,gold,6,4)
    lathe([(2.60,3.53),(2.66,3.61),(2.69,3.74),(3.06,3.91),(3.1,4.04),(3.09,4.15),(2.3,4.16)],
          [vanilla,wood,crust,wood,wafer,wood],40)
    drips(3.064,3.95,18,.175,.155)
    # Gallery rails and gingerbread spindles.
    for j in range(20):
        a=tau*j/20
        at=frame(a,2.936)
        tube([at(0,0,4.12),at(0,0,4.82)],.062,wood,5)
        bead(at(0,0,4.86),.087,gold if j%2==0 else glaze,6,4)
    for z,r,mat in [(4.28,.045,wood),(4.76,.078,crust)]:
        hoop((0,0,z),2.94,r,mat,40)
    # Tapered upper mill body. Contrast dusky wood ribs with pale sandy fill.
    lathe([(2.35,4.16),(2.34,4.44),(2.26,4.56),(1.83,8.9),(1.93,9.45),(1.95,9.71)],
          [crust,wafer,wafer,wafer,wood],40)
    for i in range(10):
        a=tau*(i+.5)/10
        at=frame(a,2.28)
        tube([at(0,0,4.40),at(0,.42,8.91),at(0,.33,9.55)],.095,wood,6,soft=False)
        bead(at(0,.20,7.19),.124,vanilla,7,4)
    for i in range(5):
        window(tau*i/5,2.178,4.99,.39,1.49)
    for j in range(5):
        a=tau*(j+.5)/5
        at=frame(a,2.05,6)
        extrude([(0,.44),(.22,0),(0,-.44),(-.22,0)],.17,glaze,at)
        bead(at(0,-.105,0),.078,gold,6,4)
    # Two piped loops with raspberry drops.
    hoop((0,0,7.125),2.041,.113,wood,40)
    hoop((0,0,7.21),2.03,.057,vanilla,40)
    tube([radial(a)*2.06+UP*(7.075-.33*(.5+.5*cos(10*a))) for a in [tau*i/90 for i in range(90)]],
         .065,vanilla,5,closed=True)
    for i in range(10):
        a=tau*i/10
        bead(radial(a)*2.075+UP*6.774,.126,glaze,7,4)
    # Mantel and ginger scallops under the cap.
    lathe([(1.92,9.23),(2.11,9.32),(2.19,9.54),(2.53,9.69),(2.57,9.78),(2.53,9.895)],
          [wood,crust,wood,teal,sea],40)
    drips(2.52,9.66,18,.20,.24,sugar)
    for i in range(12):
        a=tau*i/12
        at=frame(a,1.99)
        tube([at(0,.04,9.09),at(0,-.41,9.64)],.095,wood,5)
    # Whimsical wind-swept blue tile roof with three stepped lips.
    tiers=[(2.68,9.78,1.71,10.49),(1.98,10.43,1.00,11.32),(1.29,11.24,.58,12.03),(.77,11.93,.139,13.04)]
    for j,(r,z,r2,z2) in enumerate(tiers):
        def offset(h):
            return -.035*(h-9.7)**2,.013*(h-9.7)**2
        def scallop(k,a,r,h):
            a= (a+(.16 if j%2 else 0))*[20,16,14,10][j]
            return r*(1+.012*cos(a)), h-.089*(.5+.5*cos(a)) if k<3 else h
        outline=[(r-.29,z+.002),(r-.02,z+.035),(r,z+.145),(r-.14,z+.23),
                 (r+(r2-r)*.68,z+.64*(z2-z)),(r2,z2+.06)]
        profile=[(rr,h,*offset(h)) for rr,h in outline]
        lathe(profile,[teal,sea,foam,sea if j%2==0 else teal,teal],
              [60,48,42,30][j],scallop,cap=False)
    # Needle tip and vanilla pennant.
    centre=V((-.393,.144,13.0))
    bead(centre,.213,gold,12,6)
    tube([centre,centre+UP*1.03],.048,crust,8)
    bead(centre+UP*1.07,.104,gold)
    pennant=lambda x,y,h: centre+V((x,y,h))
    extrude([(0,.943),(-.48,1.08),(-1.21,.91),(-.79,.73),(-1.10,.52),(-.45,.66),(0,.54)],
            .08,glaze,pennant)
    # Tiny five point star on the flag.
    extrude([(-.36+.144*(1 if i%2==0 else .45)*sin(i*tau/10),.837+.144*(1 if i%2==0 else .45)*cos(i*tau/10))
             for i in range(10)],.092,vanilla,pennant)
    # Crooked copper chimney with red-banded fondant cap.
    off=V((1.54,.60,10.0))
    tube([off,off+V((0,0,1.24)),off+V((.18,0,1.53)),off+V((.18,0,1.9))],.246,wood,10)
    tube([off+V((.18,0,1.68)),off+V((.18,0,1.96))],.338,glaze,12)
    hoop(off+V((.18,0,1.966)),.305,.082,vanilla,14)
    # Bearing goes through front eaves. Shaft ends at the rotor plane.
    for a,b,r,m in [(1.63,2.045,.87,crust),(2.04,2.19,.762,gold),
                      (2.18,2.4,.62,teal),(2.36,3.36,.29,wood),(3.15,3.405,.41,gold)]:
        tube([(0,-a,8.6),(0,-b,8.6)],r,m,22,UP)
    # Small striped candy shop canopy above the door.
    for i in range(7):
        a=-.5+i/7
        x=a*2.38
        x2=x+2.38/7
        m=glaze if i%2==0 else vanilla
        p=[(x,-2.47,3.41),(x2,-2.47,3.41),(x2,-3.396,3.136),(x,-3.396,3.136)]
        f=[pt(v) for v in p]
        face(f[::-1],m)
        k=(x2-x)/2
        extrude([(x,.03),(x2,.03)]+[(x+k+k*cos(pi*t/8),-.028-k*sin(pi*t/8)) for t in range(9)],
                .055,m,frame(0,3.374,3.115))
    for side in [-1,1]:
        tube([(side*1.13,-2.42,2.64),(side*1.13,-3.36,3.105)],.048,wood,6)
        # Door lights. Slender curved sconces and bell caps.
        x=side*1.21
        tube([(x,-2.45,2.27),(x,-2.86,2.35),(x,-2.98,2.28),(x,-2.98,2.14)],.046,crust,6)
        bead((x,-2.98,1.94),(.153,.153,.222),lamp)
        tube([(x,-2.98,2.084),(x,-2.98,2.166)],.197,gold,8)
        bead((x,-2.98,1.741),.079,gold)
    finish("windmill")


def rotor():
    # Separate zero-centered mesh, so the engine can spin it independently.
    for i in range(4):
        a=tau*i/4-.55
        tangent=V((cos(a),0,-sin(a)))
        radial_sail=V((sin(a),0,cos(a)))
        def at(x,y,z):return tangent*x + radial_sail*z - FRONT*y
        extrude([(-.135,.3),(.135,.3),(.089,4.53),(-.089,4.53)],.195,crust,at)
        tube([at(0,-.098,.44),at(0,-.098,4.53)],.044,gold,6)
        shape=[(-.13,1.13),(-.62,1.34),(-1.175,4.29),(-.96,4.53),(-.12,4.51)]
        # Honey wafer wall framed in praline and cream.
        extrude(shape,.133,wafer,at)
        tube([at(x,-.07,z) for x,z in shape],.066,wood,6,FRONT,True)
        tube([at(x,-.135,z) for x,z in shape],.029,vanilla,5,FRONT,True)
        def lattice(t,v,d):
            z=1.365+t*(4.275-1.365)
            return at(-.13-v*(.48+.55*t),d,z)
        # Crisscrossed toasted lines, clipped to the two taper rails.
        for j in range(9):
            t1=j/9
            t2=(j+1)/9
            for v1,v2 in [(0,.51),(.51,1)]:
                tube([lattice(t1,v1,-.078),lattice(t2,v2,-.078)],.022,cookie,4)
                tube([lattice(t1,v2,-.076),lattice(t2,v1,-.076)],.022,cookie,4)
        tube([lattice(0,.51,-.103),lattice(1,.51,-.103)],.036,wood,5)
        for t in [0,3/9,6/9,1]:
            tube([lattice(t,0,-.119),lattice(t,1,-.119)],.047,wood,6)
        for z in [1.12,4.2]:
            extrude([(-.18,z),(.15,z),(.15,z+.13),(-.18,z+.13)],.31,glaze,at)
        extrude([(-1.14,4.294),(-.97,4.48),(-.14,4.48),(-.14,4.294)],.2,glaze,at)
        bead(at(0,0,4.536),.146,glaze,9,5)
        bead(at(-.99,0,4.49),.106,gold,8,5)
    for front,back,r,m in [(.135,-.15,.734,crust),(.24,.125,.686,gold),(.32,.22,.571,teal),(.37,.28,.396,glaze)]:
        tube([FRONT*back,FRONT*front],r,m,32,UP)
    hoop(FRONT*.30,.578,.057,vanilla,28,R,UP)
    for i in range(12):
        a=tau*i/12
        p=(R*sin(a)+UP*cos(a))*.491+FRONT*.337
        bead(p,.063 if i%3==0 else .041,gold,6,4)
    star=[((.415 if i%2==0 else .172)*sin(i*tau/16),(.415 if i%2==0 else .172)*cos(i*tau/16)) for i in range(16)]
    extrude(star,.084,gold,lambda x,y,z:V((x,y-.399,z)))
    bead((0,-.455,0),(.143,.071,.143),vanilla,12,6)
    finish("rotor")


def tree():
    lathe([(.345,0),(.29,.29),(.27,1.15)],wood,9)
    lathe([(.369,.015),(.362,.149),(.29,.19)],wafer,10)
    for j,(base,rad,height,leaves,n) in enumerate([
        (.79,1.40,1.77, fir,7),(1.69,1.129,1.61,mint,6),(2.61,.851,1.28,fir,6),
        (3.43,.607,1.416,mint,5)
    ]):
        a0=j*1.673
        def twist(k,a,r,z):
            wave=(cos(n*a+a0)+1)/2
            dent=(cos(2*n*a+a0*2)+1)/2
            return r*(1+.068*wave+.024*sin(a*3-.4*j)),z+(.18*wave+.04*dent+.052*sin(a*3))*[1,.91,.51,.14,0][k]
        def bit(x,y):
            z=base+y*height
            return rad*x,z,.08*sin(z*1.36)+.17*(z/5)**3,.025*z
        lathe([bit(.30,.021),bit(1,0),bit(.973,.099),bit(.456,.459),bit(.039,.98)],
              [dark,leaves,leaves,mint],n*3,f=twist,start=.12*j)
        def cap(k,a,r,z):
            sauce=(.5+.5*cos(a*n+a0+.88))**2
            return r*(1+.028*sin(a*3)+.043*sauce), z-(.148+.035*j)*sauce*[.78,1,.5,.04,.01][k]+.04*sin(2*a)
        lathe([bit(.719,.233),bit(.895,.214),bit(.89,.295),bit(.42,.579),bit(.033,1.036)],
              [vanilla,vanilla,sugar,sugar], n*4,f=cap,start=j*.121)
        if j<3:
            for i in range(n):
                a=(tau*i+pi-a0)/n
                c=radial(a)*(.998*rad)+V((.08*sin(base*1.36),.025*base,base+.114+.043*sin(a*3)))
                bead(c,.099-.014*j,glaze if (i+j)%3!=1 else gold,7,4)
    bead((.20,.122,4.90),.11,gold,7,4)
    finish("tree")


def cane():
    # Sweep a continuous, spiral-striped circular profile along a shepherd's crook.
    shaft_height=2.364
    hook_r=.545
    thickness=.149
    end=pi+.18
    sections=[(0,0,v*shaft_height/30) for v in range(31)]
    for j in range(1,27):
        t=end*j/26
        sections.append((t, hook_r*(1-cos(t)),shaft_height+hook_r*sin(t)))
    for j in range(1,4):
        t,x,h=sections[56]
        sections.append((t,x+j*.07*sin(t),h+j*.07*cos(t)))
    last=None
    m=16
    for i,(t,x,h) in enumerate(sections):
        dist=shaft_height+hook_r*t+max(0,i-56)*.07 if i>30 else h
        phase=dist*tau/.965
        norm=V((cos(t),0,-sin(t)))
        ring=[]
        for j in range(m):
            a=phase+tau*j/m
            rad=thickness*(.88 if i in (0,len(sections)-1) else 1.)
            ring.append(pt(V((x,0,h))+rad*(norm*cos(a)-FRONT*sin(a))))
        def stripe(j):
            return glaze if j<6 or j==11 else sugar
        if last: bridge(last,ring,stripe)
        else: face(ring[::-1],glaze)
        last=ring
    face(last,glaze)
    bead((x,0,h),.141,vanilla,9,5)
    for z in [.1,.173]:
        hoop((0,0,z),.148,.029,gold,10,cross=4)
    # Berry red gift bow with folded, petrol-green tails.
    for side in [-1,1]:
        at=lambda x,y,z:V((side*x,-.172+y,z+1.876))
        coords=[(.037,.036),(.135,.161),(.427,.259),(.529,.166),(.483,-.146),(.34,-.128),(.103,-.048)]
        extrude(coords,.075,teal,at)
        inside=[(.117,.018),(.230,.107),(.427,.193),(.471,.146),(.445,.077),(.286,.020)]
        extrude(inside,.104,sea,at)
        extrude([(.068,.01),(.247,-.055),(.30,-.316),(.40,-.524),(.255,-.464),(.177,-.599),(.095,-.302)],.051,teal,at)
    bead((0,-.225,1.897),(.143,.09,.116),gold,9,4)
    finish("cane")


def preview():
    tower=models["windmill"]
    rotor=models["rotor"]
    rotor.location=HUB
    tree=models["tree"]
    cane=models["cane"]
    tree.location=V((4.01,-1.52,.01))
    cane.location=V((-3.63,-3.60,.01))
    cane.rotation_euler.z=.19
    # Preview-only floor, lights, and camera are created after GLB export.
    bpy.ops.mesh.primitive_plane_add(size=1000,location=(0,0,-.01))
    floor=bpy.context.object
    floor.name="Preview floor"
    floor.data.materials.append(shader("Rose sherbet paper","EDC4A0"))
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
        obj.rotation_euler=(V((0,0,6.5))-obj.location).to_track_quat('-Z','Y').to_euler()
    light("Honey key",(-8,-10,17),3700,7,(1,.79,.55))
    light("Mint bounce",(6,-12,10),1270,8,(.66,.84,1))
    light("Meringue rim",(5,5,16),3900,6,(1,.885,.665))
    cam=bpy.data.cameras.new("Portrait")
    obj=bpy.data.objects.new("Portrait",cam)
    scene.collection.objects.link(obj)
    center=V((0,-.75,6.7))
    obj.location=center+V((10.8,-25,6.5))
    obj.rotation_euler=(center-obj.location).to_track_quat('-Z','Y').to_euler()
    cam.type='ORTHO'
    cam.ortho_scale=16.24
    scene.camera=obj
    scene.render.engine='CYCLES'
    scene.cycles.device='CPU'
    scene.cycles.samples=8
    scene.cycles.use_denoising=True
    scene.render.threads_mode='FIXED'
    scene.render.threads=2
    scene.render.resolution_x=764
    scene.render.resolution_y=956
    scene.render.resolution_percentage=100
    scene.render.image_settings.file_format='PNG'
    scene.view_settings.view_transform='AgX'
    scene.view_settings.look='AgX - Medium High Contrast'
    scene.render.filepath=str(out/"landmark-preview.png")
    if args.blend:
        bpy.ops.wm.save_as_mainfile(filepath=str(out/"landmark.blend"))
    if args.preview:
        bpy.ops.render.render(write_still=True)


windmill()
rotor()
tree()
cane()
if args.preview or args.blend:
    preview()
