"""Bake two small original gingerbread storefronts into standalone glTFs.

Blender -b --factory-startup --python cottages.py -- --preview
Run from the desired output directory, or pass --out <directory>.
Meter units. Blender -Y is the front. All exported geometry uses opaque
roughness and base colors. There are no texture, font or network dependencies.
"""
import math
import sys
import random
import argparse
from pathlib import Path
from math import pi, cos, sin, sqrt
import bpy
import bmesh
from mathutils import Vector as V

cmd = argparse.ArgumentParser(description=__doc__)
cmd.add_argument("--out", type=Path, default=Path.cwd())
cmd.add_argument("--preview", action="store_true")
cmd.add_argument("--save-blend", action="store_true")
cmd.add_argument("--samples", type=int, default=10)
opts = cmd.parse_args(sys.argv[sys.argv.index("--")+1:] if "--" in sys.argv else [])
out = opts.out.resolve()
out.mkdir(exist_ok=True, parents=True)
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.unit_settings.system = 'METRIC'
scene.unit_settings.scale_length = 1.
Z = V((0,0,1))
TAU = pi*2
russet,toast,ginger,honey,cream,crimson,rose,plum,lagoon,teal,glow,gold = range(12)
colors = [
    ('Cacao nib','4c2326'),('Baked edges','8b4031'),('Spiced biscuit','c96839'),
    ('Honey crumb','f2a656'),('Royal icing','fff0c9'),('Morello cherry','ab1937'),
    ('Strawberry','e63940'),('Black cherry','851730'),('Pistachio','33b4a2'),
    ('Deep mint','106563'),('Lamp light','ffc550'),('Candied orange','ff922b')
]
def rgba(hexcode):
    def lin(c):
        v = int(c,16)/255
        return v/12.92 if v <= .04045 else ((v+.055)/1.055)**2.4
    return tuple(lin(hexcode[i:i+2]) for i in (0,2,4))+(1.,)
materials = []
for index,(name,col) in enumerate(colors):
    m = bpy.data.materials.new(name)
    c = rgba(col)
    m.diffuse_color = c
    m.use_backface_culling = index != crimson
    if not m.use_nodes: m.use_nodes = True
    p = m.node_tree.nodes.get("Principled BSDF")
    p.inputs["Base Color"].default_value = c
    p.inputs["Roughness"].default_value = .83 if index in (russet,ginger,toast,honey) else .60
    if index == glow:
        p.inputs["Emission Color"].default_value = rgba("ffae33")
        p.inputs["Emission Strength"].default_value = .78
    materials.append(m)

class Model:
    def __init__(self, name):
        self.name = name
        self.vertices = []
        self.faces = []
        self.part = 0
        self.groups = []
        self.mat = []
        self.smooth = []
    def face(self, ids, mat, smooth=False):
        self.groups.append(self.part)
        self.faces.append(ids)
        self.mat.append(mat)
        self.smooth.append(smooth)
    def loft(self, loops, mat, smooth=False, closed=False, caps=True):
        n, k = len(loops[0]), len(loops)
        offset = len(self.vertices)
        for i,ring in enumerate(loops):
            assert len(ring) == n
            self.vertices.extend(tuple(pt) for pt in ring)
        if not closed and caps:
            self.face(list(range(offset,offset+n))[::-1],mat)
            self.face(list(range(offset+(k-1)*n,offset+k*n)),mat)
        for i in range(k if closed else k-1):
            a,b = offset+i*n,offset+((i+1)%k)*n
            for j in range(n):
                n1 = (j+1)%n
                self.face([a+j,a+n1,b+n1,b+j],mat,smooth)
    def piece(self,index):
        """No recentering. All five parts share the intact cottage's ground pivot."""
        names = ["Left roof and chimney", "Right roof", "Street wall and door",
                 "Garden wall", "Side walls and foundation"]
        piece = Model(names[index])
        remap = {}
        for group,face,mat,smooth in zip(self.groups,self.faces,self.mat,self.smooth):
            if group != index: continue
            ids=[]
            for old in face:
                if old not in remap:
                    remap[old]=len(piece.vertices)
                    piece.vertices.append(self.vertices[old])
                ids.append(remap[old])
            piece.face(ids,mat,smooth)
        return piece.bake()

    def bake(self):
        mesh = bpy.data.meshes.new(self.name)
        mesh.from_pydata(self.vertices,[],self.faces)
        for mat in materials: mesh.materials.append(mat)
        for f,index,s in zip(mesh.polygons, self.mat, self.smooth):
            f.material_index = index
            f.use_smooth = s
        mesh.update()
        mesh.validate()
        bm = bmesh.new()
        bm.from_mesh(mesh)
        bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
        for e in bm.edges:
            if e.is_manifold and e.calc_face_angle(0)>1.06:
                e.smooth = False
        bm.to_mesh(mesh)
        bm.free()
        mesh.update()
        obj = bpy.data.objects.new(self.name,mesh)
        scene.collection.objects.link(obj)
        mesh.calc_loop_triangles()
        print(self.name,len(mesh.vertices),'vertices',len(mesh.loop_triangles),'triangles',tuple(round(v,3) for v in obj.dimensions))
        return obj

class Plane:
    """Coordinates are horizontal, up, out from a building surface."""
    def __init__(self, origin, horiz, up=Z):
        self.origin = V(origin)
        self.h = V(horiz)
        self.up = V(up)
        self.n = self.h.cross(self.up)
    def __call__(self,x=0,y=0,d=0): return self.origin+self.h*x+self.up*y+self.n*d
    def at(self,x=0,y=0,d=0): return Plane(self(x,y,d),self.h,self.up)
    def extrude(self,outline,back,front,mat, soften=False):
        model.loft([[self(x,y,w) for x,y in outline] for w in [back,front]],mat,soften)
    def rect(self,x,y,w,h,back,front,mat,r=0):
        self.extrude(roundrect(x,y,w,h,r),back,front,mat)
    def disc(self,x,y,rx,ry,back,front,mat,n=16):
        self.extrude(ellipse(x,y,rx,ry,n),back,front,mat,True)
    def pipe(self, pts, d, r, mat, n=6, loop=False):
        tube([self(x,y,d) for x,y in pts],r,mat,n,loop)
    def ball(self,x,y,d,rx,mat,ry=None,rz=None,n=7,k=4):
        ry = rx if ry is None else ry
        rz = rx if rz is None else rz
        model.loft([[self(x+rx*cos(a)*cos(b),y+ry*sin(b),d+rz*cos(b)*sin(a))
                     for a in angles(n)] for b in [-1.38+2.76*i/k for i in range(k+1)]],mat,True)

def angles(n): return [i*TAU/n for i in range(n)]
def ellipse(x,y,rx,ry,n): return [(x+rx*cos(a),y+ry*sin(a)) for a in angles(n)]
def roundrect(x,y,w,h,r):
    if r<=0: return [(x-w/2,y-h/2),(x+w/2,y-h/2),(x+w/2,y+h/2),(x-w/2,y+h/2)]
    r = min(r,w*.48,h*.48)
    return [(x+dx*(w/2-r)+r*cos(a+i*pi/4),y+dy*(h/2-r)+r*sin(a+i*pi/4))
            for dx,dy,a in [(1,1,0),(-1,1,pi/2),(-1,-1,pi),(1,-1,pi*1.5)] for i in range(3)]
def arch(x,y,w,h,n=12):
    radius=w/2
    return [(x-radius,y),(x+radius,y)] + [(x+radius*cos(a*pi/n), y+h-radius+radius*sin(a*pi/n)) for a in range(n+1)]

def tube(path, r, mat, n=6, closed=False):
    pts = list(map(V,path))
    basis = None
    rings = []
    for i,p in enumerate(pts):
        v = V()
        if i or closed: v += (p-pts[i-1]).normalized()
        if i<len(pts)-1 or closed: v += (pts[(i+1)%len(pts)]-p).normalized()
        v.normalize()
        if basis is None: basis = v.orthogonal().normalized()
        basis = (basis-v*v.dot(basis)).normalized()
        local = v.cross(basis)
        rad = r if isinstance(r,(float,int)) else r[i]
        rings.append([p+rad*(basis*cos(a)+local*sin(a)) for a in angles(n)])
    model.loft(rings,mat,True,closed)

def ribbon_cane(p1,p2,r,turns=3.5,n=8):
    # Inlaid spiral stripe cuts, with a shared outline to avoid sticker geometry.
    v = V(p2)-V(p1)
    axis = v.normalized()
    a = axis.orthogonal().normalized()
    b = a.cross(axis)
    segments = math.ceil(turns*6)
    offs = len(model.vertices)
    def idx(i,j): return offs + i*n + j%n
    for i in range(segments+1):
        t = i/segments
        for angle in angles(n):
            theta = angle + t*turns*TAU
            model.vertices.append(tuple(V(p1)+v*t+r*(cos(theta)*a+sin(theta)*b)))
        if i:
            for j in range(n):
                model.face([idx(i-1,j),idx(i-1,j+1),idx(i,j+1),idx(i,j)],cream if j%4 < 2 else crimson,True)
    model.face([idx(0,j) for j in reversed(range(n))],cream)
    model.face([idx(segments,j) for j in range(n)],cream)

def sweet(f,x,y,d,r,base=cream,candy=crimson,n=18):
    f.disc(x,y,r*1.09,r*1.09,d-.04,d+.012,russet,n)
    f.disc(x,y,r,r,d,d+.044,base,n)
    for i in range(6):
        a = TAU*i/6
        def pt(scale,angle): return (x+scale*r*cos(a+angle),y+scale*r*sin(a+angle))
        # raised, bent stripes like a cut peppermint
        pts = [pt(.07,-.3),pt(.6,0),pt(.995,.39),pt(.995,.87),pt(.7,.53),pt(.45,.28)]
        o = len(model.vertices)
        model.vertices.extend([tuple(f(u,v,d+.046)) for u,v in pts])
        model.face([o+j for j in range(len(pts))],candy)
    f.disc(x,y,r*.15,r*.15,d+.03,d+.054,candy,8)

def drapes(f, low, high, left, right, front, back, lobes, amp, mat=cream):
    pts = [(left,high),(left,low)]
    for i in range(lobes):
        size = (right-left)/lobes
        ht = amp*(1.3 if i%4==0 else .7 if i%2 else 1)
        for t in [.18,.46,.62,.82,1.0]:
            pts.append((left+size*(i+t),low-ht*sin(t*pi)**.82))
    pts.append((right,high))
    f.extrude(pts,back,front,mat)

def shell(width,depth,eave,peak,off,origin=(0,0,0),turn=False,is_bakery=False,small=False):
    """Bowed gables. The end points of the shingle courses follow the same shape."""
    core=V(origin)
    u = V((0,1,0)) if turn else V((1,0,0))
    v = V((-1,0,0)) if turn else V((0,1,0))
    def xyz(x,y,z): return core + x*u + y*v + z*Z
    hw,hd=width*.5,depth*.5
    end = Plane(xyz(0,-hd,0),u)
    ext, over, dip = (.14,.13,.08) if small else (.37,.31,.31)
    step = 8
    def locus(side,t):
        endx = side*(hw+ext)
        return off+(endx-off)*t,peak+(eave-peak)*t-4*dip*t*(1-t)
    def line(side): return [locus(side,t/step) for t in range(step+1)]
    wall = [(-hw,0),(hw,0)]
    for sign in (1,-1):
        pts=[(x,z) for x,z in line(sign) if abs(x)<hw]
        if sign==1: wall.extend([(hw,eave+.10)]+list(reversed(pts)))
        else: wall.extend(pts[1:]+[(-hw,eave+.10)])
    if not small and not is_bakery:
        # Separate wafer slabs produce proper inner faces as a house falls apart.
        gauge = .172
        model.part=2
        end.extrude(wall,-gauge,0,ginger)
        model.part=3
        end.extrude(wall,-depth,-depth+gauge,ginger)
        model.part=4
        for side in (-1,1):
            end.rect(side*(hw-gauge*.5), (eave+.11)*.5, gauge,eave+.11,
                     -depth+gauge,-gauge,ginger)
        end.rect(0,.057,width-gauge*2,.114,-depth+gauge,-gauge,toast)
        for j in range(7):
            end.rect(0,.127,width-gauge*2.1,.033,-depth+gauge+.437*j,
                     -depth+gauge+.437*j+.421,honey if j%2 else ginger)
    else:
        end.extrude(wall,-depth,0,ginger)
    for sign in (-1,1):
        model.part = 0 if sign < 0 else 1
        path = line(sign)
        end.extrude([(x,z-.13) for x,z in path]+[(x,z+.04) for x,z in path[::-1]],-depth-over,over,russet)
        # The eaves turn upward slightly; the light glaze rests above a dark rim.
        for y in (-hd-over,hd+over):
            tube([xyz(x,y,z-.105) for x,z in path],.055 if small else .095,honey,6)
            tube([xyz(x,y,z+.057) for x,z in path],.084 if small else .125,cream,7)
        edge=Plane(xyz(sign*(hw+ext),0,eave),sign*v)
        edge.rect(0,-.05,depth+2*over,.21,-.10,.05,toast)
        drapes(edge,.04,.14,-hd-over-.015,hd+over+.015,.104,.015,5 if small else 14,.15 if small else .22)
        if not small:
            # Biscuity eave supports
            for yy in (-hd*.79,hd*.79):
                tube([xyz(sign*hw,yy,eave-.42),xyz(sign*(hw+ext-.04),yy,eave-.06)],.1,toast,5)
        count = 3 if small else 6
        columns = 4 if small else round((depth+2*over)/.56)
        palette=[teal,lagoon,lagoon,lagoon] if is_bakery else [crimson,crimson,rose,plum]
        for row in range(count):
            left,right=-hd-over+.035,hd+over-.035
            delta = (right-left)/columns
            edges = [left]+[left+delta*(i+(.48 if row%2 else 0)) for i in range(0 if row%2 else 1,columns)]+[right]
            for j in range(len(edges)-1):
                mid = (edges[j]+edges[j+1])*.5
                radius = (edges[j+1]-edges[j])*.51
                scallop = .27*rng.uniform(.78,1.11)
                lip = [(mid+radius*a, (row+.75+scallop*sqrt(max(0,1-a*a)))/count) for a in [-1,-.83,-.48,0,.48,.83,1]]
                outline = [(mid-radius,(row-.23)/count)]+lip+[(mid+radius,(row-.23)/count)]
                def tile_pt(y,t,h):
                    t=max(0,t)
                    x,z=locus(sign,t)
                    thick=(.035+.07*(t*count-row)+h)*(.65 if small else 1.)
                    return xyz(x+sign*.47*thick,y,z+thick)
                model.loft([[tile_pt(y,t,h) for y,t in outline] for h in [0,.065]],rng.choice(palette))
        # Soft icing cap along the ridge; rounded fingers overlap the top row.
        profile=[]
        samples = 48 if not small else 18
        for idx in range(samples+1):
            f=idx/samples
            y= -hd-over + (depth+2*over) * f
            fall=(.095+.048*(.5+.5*cos(f*TAU*7))+.021*cos(f*TAU*3))*(1.32 if small else 1.)
            x,z=locus(sign,fall)
            lip=.041 if small else .061
            height=.287 if not small else .190
            profile.append([xyz(off,y,peak+.065),xyz(off,y,peak+height),
                            xyz(x,y,z+height),xyz(x+sign*lip*.8,y,z+height-lip*.5),
                            xyz(x+sign*lip*.7,y,z+height-lip*1.33),xyz(x-sign*lip*.35,y,z+.072)])
        model.loft(profile,cream,True)
    model.part=0
    tube([xyz(off,-hd-over,peak+.135),xyz(off,hd+over,peak+.135)],.09 if small else .135,cream,9)
    for sign in (-1,1):
        tip = Plane(xyz(off,sign*(hd+over),peak+.1),u)
        tip.ball(0,0,0,.1 if small else .148,cream,n=8,k=4)
    return end

def casement(f,x,z,w,h,box=True,shade=True,trim=lagoon):
    # Sugar limestone, dark recess, honey pane, slender mullions.
    t=f.at(x,z)
    for k,depth,mat in [(.15,.05,toast),(.09,.085,cream),(.025,.105,russet),(-.058,.115,glow)]:
        t.rect(0,0,w+2*k,h+2*k,.0,depth,mat,.18+k*.45)
    t.rect(0,0,.068,h-.032,.11,.162,toast)
    t.rect(0,.048,w-.025,.062,.11,.165,toast)
    t.rect(0,-h/2-.125,w+.46,.15,.03,.26,russet,.055)
    t.rect(0,-h/2-.072,w+.50,.095,.055,.27,cream,.042)
    if shade:
        for side in (-1,1):
            cx=side*(w*.5+.23)
            t.rect(cx,.005,.235,h-.016,.01,.108,teal if trim==lagoon else plum,.04)
            for i in range(5):
                t.rect(cx,(i-2)*.176*h,.186,h*.127,.107,.142,trim)
    if box:
        t.rect(0,-h/2-.21,w*.94,.24,.14,.37,toast,.05)
        t.rect(0,-h/2-.142,w+.02,.10,.15,.395,honey,.038)
        for j in range(5):
            a = (j-2)*w*.192
            t.ball(a,-h/2-.03+(.04 if j%2 else 0),.275,.115,
                   [teal,crimson,lagoon,rose,teal][j],.116 if j%2 else .165,.095,6,3)

def roundlight(f,x,z,r,d=.05):
    f.disc(x,z,r*1.3,r*1.3,0,d+.012,toast,20)
    f.disc(x,z,r*1.175,r*1.175,d,d+.07,cream,20)
    f.disc(x,z,r*.99,r*.99,d+.065,d+.09,russet,20)
    f.disc(x,z,r*.87,r*.87,d+.085,d+.105,glow,20)
    for q in (0,1):
        f.rect(x,z,.06 if q else r*1.9,r*1.9 if q else .058,d+.10,d+.145,toast)
    f.disc(x,z,r*.16,r*.16,d+.13,d+.16,honey,8)

def doorway(f,x,dye=teal,small=False):
    t=f.at(x)
    w=1.08 if not small else .975
    h=2.015
    for k,d,mat in [(.195,.073,toast),(.133,.124,honey),(.045,.15,russet),(-.042,.17,dye)]:
        t.extrude(arch(0,.079,w+2*k,h+k),0,d,mat)
    t.pipe(arch(0,.125,w+.26,h+.08)[0:1]+arch(0,.125,w+.26,h+.08)[-1:0:-1]+[(w/2+.13,.125)],.132,.058,cream,7)
    for j in range(-2,3):
        dx=j*(w-.1)/5
        z= .079+h-w/2+sqrt(max(0.,(w/2-.05)**2-dx**2))
        t.rect(dx,(z+.14)/2,.018,z-.14,.17,.18,russet)
    for j in range(4):
        t.rect((j-1.5)*w*.207,.70,w*.175,.87,.167,.194,lagoon if dye==teal else crimson,.06)
    roundlight(t,0,1.54,.226,.166)
    t.disc(.316,.946,.073,.093,.198,.22,russet,9)
    t.ball(.316,.946,.249,.065,gold,n=7,k=3)
    for z in (.37,1.205):
        t.rect(-w*.355,z,w*.24,.054,.185,.212,russet)
        t.disc(-w*.24,z,.045,.045,.194,.223,russet,8)
    t.rect(0,.065,w+.55,.13,0,.56,toast,.048)
    t.rect(0,.144,w+.42,.065,.02,.43,honey,.028)
    for j in range(-2,3):
        a=pi/2+.44*j
        t.ball(.704*cos(a),1.56+.704*sin(a),.132,.083,cream if j%2 else rose,n=6,k=3)

def pretzel(f,x,z,scale,depth):
    """Bent double loop of shiny bread over a cocoa relief."""
    pts=[(-.368,-.19),(-.272,-.141),(-.13,-.021),(.035,.142),(.146,.267),
         (.255,.321),(.363,.303),(.463,.234),(.516,.113),(.51,-.017),(.448,-.117),
         (.322,-.205),(.171,-.263),(0,-.284)]
    for rad,d,mat in [(.103,depth,russet),(.072,depth+.077,gold)]:
        path = [f(x+u*scale,z+v*scale,d+(.092 if i==0 else .048 if i<4 else 0)) for i,(u,v) in enumerate(pts)]
        path += [f(x-u*scale,z+v*scale,d+(.086 if i==0 else .024 if i==1 else 0)) for i,(u,v) in reversed(list(enumerate(pts[:-1])))]
        tube(path,rad*scale,mat,8)
    for sign in [-1,1]:
        for u,v in [(.516,.089),(.277,.316),(.116,-.269)]:
            f.ball(x+sign*u*scale,z+v*scale,depth+.15,.026*scale,cream,n=5,k=2)

def flourishes(f,sz=1.0):
    for side in (-1,1):
        # Rolled baroque frosting stroke, visible from the street.
        points=[(.13,2.61),(.36,2.57),(.68,2.565),(.978,2.61),(1.164,2.77),(1.18,2.91),(1.066,2.998),(.952,2.996),(.886,2.91),(.914,2.83),(.986,2.834)]
        f.pipe([(x*side*sz,z) for x,z in points],.073,.042,cream,6)
        for x,z,r in [(1.285,3.035,.064),(1.45,2.82,.05),(.765,3.126,.043)]:
            f.ball(side*x*sz,z,.05,r,cream,n=6,k=3)

def stamp(f,x,z,s):
    # Diamond cookie impressions with a raised golden edge and a dark center.
    for dx,dy in [(0,0),(-1,-1),(1,-1),(0,-2)]:
        cx=x+dx*s
        cz=z+dy*s
        f.extrude([(cx-s*.83,cz),(cx,cz-s*.83),(cx+s*.83,cz),(cx,cz+s*.83)],0,.016,honey)
        f.extrude([(cx-s*.61,cz),(cx,cz-s*.61),(cx+s*.61,cz),(cx,cz+s*.61)],.015,.019,toast)
        f.extrude([(cx-s*.46,cz-.015),(cx,cz-s*.46-.015),(cx+s*.46,cz-.015),(cx,cz+s*.46-.015)],.019,.024,ginger)

def lantern(f,x,z):
    b=f.at(x,z)
    b.rect(0,.072,.098,.48,.005,.084,russet)
    b.rect(0,.266,.064,.055,.042,.345,russet)
    b.pipe([(0,.264),(0,.141)],.31,.022,russet,5)
    b.rect(0,0,.164,.225,.216,.382,glow,.019)
    for h in (-.14,.134):
        b.rect(0,h,.218,.06,.19,.398,russet,.022)
    for a in (-1,1):
        b.rect(a*.081,0,.024,.242,.356,.386,russet)

def chimney(x,y,base,top):
    f=Plane((x,y,base),(1,0,0))
    h=top-base
    f.extrude([(-.33,0),(.33,0),(.272,h),(-.278,h)],-.25,.25,toast)
    for j in range(4):
        f.rect(0,h-.24-.31*j,.61,.257,-.262,.262,ginger,.035)
        f.rect((-1)**j*.093,h-.24-.31*j,.032,.27,.26,.27,toast)
    f.rect(0,h-.12,.738,.133,-.328,.328,russet,.046)
    f.rect(0,h+.01,.804,.185,-.352,.352,honey,.058)
    f.rect(0,h+.131,.84,.135,-.37,.37,cream,.065)
    f.rect(0,h+.2,.548,.031,-.23,.23,russet)
    drapes(f,h+.098,h+.17,-.342,.39,.394,.335,5,.125)
    f.ball(-.238,h+.055,.378,.062,cream,.147,.054,7,4)

def corners(hw,hd,h):
    for side in (-1,1):
        for end in (-1,1):
            model.part=2 if end<0 else 3
            x=side*(hw-.025)
            y=end*(hd-.033)
            ribbon_cane((x,y,.225),(x,y,h-.065),.142,2.56)
            for z in (.173,h-.105):
                tube([(x,y,z-.107),(x,y,z+.105)],.163,cream,8)

def baseboard(f,width,eave,side=False):
    f.rect(0,.124,width+.144,.235,-.1,.083,russet,.041)
    f.rect(0,.281,width+.08,.113,-.094,.066,honey,.044)
    f.rect(0,eave-.125,width,.16,-.037,.062,toast)
    for index in range(round(width/.43)):
        s = round(width/.43)
        size = (width-.075)/s
        x = size*(index-(s-1)/2)
        f.rect(x,.131,size-.028,.16,.08,.106,toast,.035)
    if side:
        for a in (-1,1):
            for j in range(3):
                f.rect(a*(width*.5-.224),.59+j*.55,.325 if j%2 else .41,.149,.003,.035,honey,.04)

def make_cottage():
    global model,rng
    model=Model("Rowan · Cherry Cottage")
    rng=random.Random(59)
    w,d,h=4.22,3.40,2.64
    hw,hd=w/2,d/2
    shell(w,d,h,5.14,-.135)
    front=Plane((0,-hd,0),(1,0,0))
    rear=Plane((0,hd,0),(-1,0,0))
    for f in (front,rear):
        model.part=2 if f is front else 3
        baseboard(f,w,h)
        roundlight(f,0,3.43,.45)
        for side in (-1,1):
            for j in range(5):
                a=pi*.5+side*(.345+j*.27)
                f.ball(.67*cos(a),3.416+.67*sin(a),.045,.055 if j%2 else .043,cream,n=6,k=3)
    model.part=2
    flourishes(front)
    sweet(front,0,2.56,.09,.165)
    sweet(front,-.126,4.427,.085,.178)
    doorway(front,0)
    for side in (-1,1):
        model.part=2
        casement(front,side*1.334,1.472,.695,.871,True,True)
        model.part=4
        s=Plane((side*hw,0,0),(0,side,0))
        baseboard(s,d,h,True)
        casement(s,0,1.455,1.055,1.024,True,True)
        model.part=3
        casement(rear,side*1.04,1.38,.785,.931,False,False)
        model.part=4
        for j in (-1,1):
            sweet(s,j*1.207,1.815,.051,.144)
            stamp(s,j*1.123,1.391,.126)
    corners(hw,hd,h)
    model.part=0
    chimney(-1.27,.583,3.18,5.28)
    return model.bake()

def awning(f,cx,z,width):
    t=f.at(cx,z)
    count=9
    t.rect(0,.026,width+.145,.115,0,.22,russet,.041)
    def pt(x,i):
        return t(x,-.405*(1-cos(pi*i*.5))-.123*i,.12+.801*sin(pi*i/2))
    for j in range(count):
        x1=(j/count-.5)*width
        x2=((j+1)/count-.5)*width
        mid=(x1+x2)/2
        shade=crimson if j%2==0 else cream
        loops = [[pt(x1,k/5),pt(x2,k/5),pt(x2,k/5)-Z*.043,pt(x1,k/5)-Z*.043] for k in range(6)]
        model.loft(loops,shade,True)
        flap=[(x1,-.51),(x1,-.593)]
        flap += [(mid+(x2-x1)*.5*cos(k*pi/8),-.593-.144*sin(pi*k/8)) for k in range(7,-1,-1)]
        flap.append((x2,-.51))
        t.extrude(flap,.887,.947,shade,True)
        t.pipe(flap[1:-1],.948,.017,honey,5)
    for s in (-1,1):
        tube([t(s*(width/2-.11),-.84,.012),t(s*(width/2-.11),-.562,.885)],.031,russet,6)

def display(f,cx,width):
    t=f.at(cx,1.287)
    for k,d,mat in [(.18,.046,toast),(.117,.114,cream),(.039,.16,teal),(-.035,.176,glow)]:
        t.rect(0,0,width+k*2,1.393+k*2,.0,d,mat,.097)
    for j in range(5):
        x=width*(j-2)/4
        t.rect(x,0,.081,1.416,.175,.221,teal)
    for z in [-.049,.427]:
        t.rect(0,z,width,.075,.175,.234,teal)
    for i in range(4):
        x=(i-1.5)*width/4
        t.rect(x,-.58,.40,.062,.195,.31,toast,.026)
        t.ball(x,-.473,.246,.192,honey,.108,.123,9,4)
        if i%2:
            for k in range(3):
                j=(k-1)*.085
                t.pipe([(x+j-.025,-.45),(x+j+.014,-.406)],.355,.017,cream,5)
        else:
            t.pipe([(x+.081*cos(th)*i/10,-.462+.044*sin(th)*i/10) for i,th in enumerate([k*.815 for k in range(12)])],.37,.017,toast,5)
    t.rect(0,-.781,width+.485,.13,.20,.473,russet,.038)
    t.rect(0,-.739,width+.575,.084,.209,.485,honey,.034)

def make_bakery():
    global model,rng
    model=Model("Clover · The Pretzel Bakery")
    rng=random.Random(29)
    w,d,h=4.54,3.56,2.94
    hw,hd=w/2,d/2
    shell(d,w,h,5.16,.136,turn=True,is_bakery=True)
    front=Plane((0,-hd,0),(1,0,0))
    rear=Plane((0,hd,0),(-1,0,0))
    for f in (front,rear): baseboard(f,w,h)
    for side in (-1,1):
        model.part=4
        s=Plane((side*hw,0,0),(0,side,0))
        baseboard(s,d,h,True)
        roundlight(s,0,3.689,.379)
        casement(s,0,1.504,1.237,1.051,True,True,crimson)
        casement(rear,side*1.03,1.501,.961,1.085,False,False)
        for j in (-1,1):
            sweet(s,j*1.00,2.443,.046,.144)
            stamp(s,j*1.205,1.765,.099)
    doorway(front,1.348,plum,True)
    display(front,-.743,2.179)
    awning(front,-.742,2.766,2.652)
    lantern(front,1.969,2.14)
    corners(hw,hd,h)
    # Attached high dormer with a gold pretzel shop sign.
    dormer=shell(1.73,1.49,.948,1.961,.035,origin=(-.627,-1.237,3.039),small=True,is_bakery=False)
    dormer.rect(0,.104,1.969,.184,-.05,.153,russet,.063)
    dormer.rect(0,.194,2.087,.113,-.049,.167,honey,.051)
    dormer.disc(0,.846,.779,.610,.01,.095,cream,21)
    dormer.disc(0,.846,.724,.561,.091,.12,teal,21)
    pretzel(dormer,0,.814,1.009,.152)
    sweet(dormer,.018,1.531,.061,.105)
    chimney(1.398,.876,3.42,5.531)
    return model.bake()

def export(obj,stem):
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active=obj
    bpy.context.view_layer.update()
    print("DIMENSIONS",obj.name,tuple(round(v,3) for v in obj.dimensions))
    bpy.ops.export_scene.gltf(filepath=str(out/(stem+".glb")),export_format="GLB",
        export_yup=True,use_selection=True,export_materials="EXPORT",export_normals=True,
        export_animations=False, export_cameras=False)

def studio(cottage,bakery):
    cottage.location=(-3.29,.09,0)
    bakery.location=(3.29,.23,0)
    cottage.rotation_mode = bakery.rotation_mode = "XYZ"
    cottage.rotation_euler.z=-.352
    bakery.rotation_euler.z=.377
    scene.world = bpy.data.worlds.new('Sky')
    if not scene.world.use_nodes: scene.world.use_nodes=True
    bg=scene.world.node_tree.nodes.get('Background')
    bg.inputs[0].default_value=rgba('e2e5ff')
    bg.inputs[1].default_value=.64
    def area(pos,watts,sz,color):
        bulb=bpy.data.lights.new('Studio',type="AREA")
        bulb.energy=watts
        bulb.shape='DISK'
        bulb.size=sz
        bulb.color=rgba(color)[:3]
        light=bpy.data.objects.new('Softbox',bulb)
        scene.collection.objects.link(light)
        light.location=pos
        light.rotation_euler=(V((0,0,2))-V(pos)).to_track_quat('-Z','Y').to_euler()
    area((-7,-6,9),1220,5.1,'ffe3bd')
    area((7,-4,5),482,6.7,'ffebdf')
    area((2,5,9),1320,5,'fff2d6')
    bpy.ops.mesh.primitive_plane_add(size=200,location=(0,0,-.006))
    base=bpy.context.object
    base.name='Studio cyclorama (not exported)'
    mat=bpy.data.materials.new("Powder blue")
    mat.diffuse_color=rgba('8babae')
    base.data.materials.append(mat)
    camera=bpy.data.cameras.new('Storybook')
    cam=bpy.data.objects.new('Studio camera',camera)
    scene.collection.objects.link(cam)
    scene.camera=cam
    camera.type="ORTHO"
    camera.ortho_scale=15.5
    cam.location=(0,-20,9.5)
    cam.rotation_euler=(V((0,0,2.51))-cam.location).to_track_quat('-Z','Y').to_euler()
    scene.render.engine='CYCLES'
    scene.cycles.samples=opts.samples
    scene.cycles.max_bounces=4
    scene.cycles.use_denoising=True
    scene.render.threads_mode='FIXED'
    scene.render.threads=3
    scene.render.resolution_x,scene.render.resolution_y=1480,850
    scene.render.resolution_percentage=100
    scene.view_settings.view_transform='AgX'
    scene.view_settings.look='AgX - Medium High Contrast'
    scene.render.filepath=str(out/'cottages.png')

if __name__ == "__main__":
    cottage=make_cottage()
    export(cottage,"cottage")
    whole_triangles=len(cottage.data.loop_triangles)
    split_triangles=0
    for i in range(5):
        piece=model.piece(i)
        split_triangles+=len(piece.data.loop_triangles)
        export(piece,"crumble"+str(i))
        bpy.data.objects.remove(piece,do_unlink=True)
    assert whole_triangles==split_triangles
    bakery=make_bakery()
    export(bakery,"bakery")
    if opts.preview or opts.save_blend:
        # Preview the result after a fresh glTF import to catch coordinate,
        # normal or material errors in the actual runtime files.
        for item in (cottage,bakery):
            bpy.data.objects.remove(item,do_unlink=True)
        def reimport(stem):
            bpy.ops.object.select_all(action="DESELECT")
            bpy.ops.import_scene.gltf(filepath=str(out/(stem+".glb")))
            meshy=[o for o in bpy.context.selected_objects if o.type=="MESH"]
            assert len(meshy)==1, "Expected one mesh"
            obj = meshy[0]
            assert min(v.co.z for v in obj.data.vertices) >= -.002
            assert len(obj.data.materials)<=12
            obj.data.calc_loop_triangles()
            assert len(obj.data.loop_triangles)<25000
            return obj
        studio(reimport("cottage"),reimport("bakery"))
        if opts.save_blend:
            bpy.ops.wm.save_as_mainfile(filepath=str(out/"Cottages.blend"),compress=True)
        if opts.preview:
            bpy.ops.render.render(write_still=True)
