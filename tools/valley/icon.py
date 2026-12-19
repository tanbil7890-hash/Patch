"""Sugarwheel app icon for Patch.

Build the full set from this script on macOS:
    blender -b --factory-startup -t 2 --python icon.py -- --package
A quick PNG proof can be rendered by passing --size 384 instead.
All geometry and materials are procedural. No external imagery is used.
"""
from pathlib import Path
from math import tau, sin, cos
import sys
import argparse
import subprocess
import bpy
from mathutils import Vector as Vec

p=argparse.ArgumentParser()
p.add_argument("--out", type=Path, default=Path(__file__).resolve().parent)
p.add_argument("--size", type=int, default=1024)
p.add_argument("--package", action="store_true")
p.add_argument("--blend", action="store_true")
args=p.parse_args(sys.argv[sys.argv.index("--")+1:] if "--" in sys.argv else [])
if args.package and args.size!=1024:
    p.error("macOS packaging requires the full 1024-pixel master.")
OUT=args.out.resolve()
OUT.mkdir(parents=True,exist_ok=True)

bpy.ops.wm.read_factory_settings(use_empty=True)
scene=bpy.context.scene


def linear(s):
    def gamma(a):
        return a/12.92 if a<=.04045 else ((a+.055)/1.055)**2.4
    return (*[gamma(int(s[j:j+2],16)/255) for j in (0,2,4)],1)


def shell(label, color, roughness=.36, metal=.0, coat=.1, glow=.0, gradient=None):
    mat=bpy.data.materials.new(label)
    mat.use_nodes=True
    base=linear(color)
    mat.diffuse_color=base
    nodes=mat.node_tree.nodes
    links=mat.node_tree.links
    bs=nodes.get('Principled BSDF')
    bs.inputs['Base Color'].default_value=base
    bs.inputs['Roughness'].default_value=roughness
    bs.inputs['Metallic'].default_value=metal
    bs.inputs['Coat Weight'].default_value=coat
    bs.inputs['Coat Roughness'].default_value=.17
    bs.inputs['IOR'].default_value=1.43
    if glow:
        bs.inputs['Emission Color'].default_value=base
        bs.inputs['Emission Strength'].default_value=glow
    if gradient:
        tex=nodes.new('ShaderNodeTexCoord')
        separate=nodes.new('ShaderNodeSeparateXYZ')
        ramp=nodes.new('ShaderNodeValToRGB')
        ramp.color_ramp.elements[0].color=base
        ramp.color_ramp.elements[1].color=linear(gradient)
        ramp.color_ramp.interpolation='EASE'
        links.new(tex.outputs['Generated'],separate.inputs[0])
        links.new(separate.outputs['Y'],ramp.inputs[0])
        links.new(ramp.outputs[0],bs.inputs['Base Color'])
    return mat


teal=shell('Candy shop enamel','042E42',.39,.16,.17,gradient='026E7D')
lip=shell('Polished mint edge','0F4C57',.33,.14,.33,gradient='2CC6B9')
shadow=shell('Seaglass foot','092839',.36,.21,.15)
icing=shell('Vanilla sugar','FFF3D7',.26,.0,.30,.035)
poppy=shell('Scarlet ribbon','EB091A',.232,.0,.34,.019)
ruby=shell('Crimson glass','A30B1A',.275,.0,.18)
meringue=shell('Folded cream','FDD49C',.31,.0,.18)
honey=shell('Warm butter','FFB729',.24,.18,.19,.24)
topaz=shell('Lemon custard','FFDF73',.29,.06,.18,.31)
glint=shell('Vanilla glints','FFF9E5',.205,.04,.33,.48)


def sculpt(name, rows, underside=None, lid=None):
    # Lofts use a common perimeter resolution. Rows have coordinates and a
    # material, or a segment-indexed material function, for the band below.
    verts=[]; faces=[]; finishes=[]
    N=len(rows[0][0])
    for k,(coords,material) in enumerate(rows):
        assert len(coords)==N
        base=len(verts)
        verts.extend(coords)
        if k==0:
            if underside:
                faces.append(tuple(reversed(range(N))))
                finishes.append(underside)
            continue
        for i in range(N):
            j=(i+1)%N
            faces.append((base-N+i,base-N+j,base+j,base+i))
            finishes.append(material(i) if callable(material) else material)
    if lid:
        faces.append(tuple(range(base,base+N)))
        finishes.append(lid)
    mesh=bpy.data.meshes.new(name)
    mesh.from_pydata(verts,[],faces)
    palette=list(dict.fromkeys(finishes))
    for mat in palette:mesh.materials.append(mat)
    for f,m in zip(mesh.polygons,finishes):
        f.material_index=palette.index(m)
        f.use_smooth=True
    mesh.update()
    ob=bpy.data.objects.new(name,mesh)
    scene.collection.objects.link(ob)
    return ob


def tile():
    # Continuous square superellipse with a slender softly chamfered lip.
    rows=[]
    for scale,z,m in [(3.85,-.45,shadow),(4.015,-.427,shadow),(4.104,-.344,shadow),
                      (4.131,-.166,shadow),(4.13,-.046,lip),(4.09,.055,lip),
                      (4.025,.117,lip),(3.953,.142,teal),(3.844,.152,teal),
                      (3.70,.148,teal),(3.54,.148,teal),(3.10,.148,teal)]:
        perimeter=[]
        for index in range(240):
            a=tau*index/240
            xx,yy=cos(a),sin(a)
            r=scale/(abs(xx)**5.0+abs(yy)**5.0)**.2
            perimeter.append((xx*r,yy*r,z))
        rows.append((perimeter,m))
    sculpt("Lagoon confectionery tile", rows, underside=shadow, lid=teal)


def bonbon():
    # Six red and six cream wedges follow the same curved cut as the candy
    # in the bakery windows. Rotating the rings shapes an unbroken wheel.
    rows=[]
    count=288
    def layer(radius,height,twist,puffed,side=False):
        ring=[]
        for index in range(count):
            a=tau*index/count
            crease=(.5+.5*cos(12*a))**3
            plump=((1.-cos(12*a))*.5)
            r=radius-(.014*crease if side else 0.)
            z=height+puffed*(.052*plump-.011*crease)
            angle=a+twist+.19
            ring.append((r*cos(angle),r*sin(angle)+.03,z))
        if side:
            mat=lambda i:ruby if i//24%2==0 else meringue
        else:
            mat=lambda i:poppy if i//24%2==0 else icing
        rows.append((ring,mat))
    for r,z,sw,p,side in [(2.75,.163,1.055,0,True),(2.93,.19,1.033,0,True),
                          (3.067,.293,1.00,0,True),(3.153,.451,.974,0,True),
                          (3.18,.623,.952,.09,False),(3.174,.793,.942,.22,False),
                          (3.113,.952,.92,.47,False),(3.008,1.05,.89,.73,False),
                          (2.907,1.109,.855,.9,False)]:
        layer(r,z,sw,p,side)
    for j in range(1,69):
        r=2.907*(1.-j/69)
        t=r/2.907
        h=1.109+.36*(1.-t**2)
        twist=-.603+.997*t**.69+.461*t**1.78
        layer(r,h,twist,min(1.,r/.68)*(.9+.10*(1.-t)))
    sculpt("Peppermint pinwheel",rows,underside=meringue,lid=poppy)


def sparkle(label,x,y,rx,ry,rot,mat):
    rows=[]
    # A gently rounded four-point candy star.
    for scale,z,m in [(.88,.151,honey),(.996,.202,honey),(1,.250,mat),(.89,.31,mat),
                      (.63,.353,mat),(.34,.384,mat),(.08,.399,mat)]:
        ring=[]
        for i in range(64):
            a=tau*i/64
            u=rx*scale*(.91*cos(a)**3+.09*cos(a))
            v=ry*scale*(.91*sin(a)**3+.09*sin(a))
            ring.append((x+u*cos(rot)-v*sin(rot),y+u*sin(rot)+v*cos(rot),z))
        rows.append((ring,m))
    sculpt(label,rows,underside=honey,lid=mat)


def point_at(ob,position):
    ob.rotation_euler=(Vec(position)-ob.location).to_track_quat('-Z','Y').to_euler()


def area(label,location,power,size,color,short=None):
    data=bpy.data.lights.new(label,'AREA')
    data.shape='DISK' if short is None else 'RECTANGLE'
    data.size=size
    if short is not None:data.size_y=short
    data.energy=power
    data.color=color
    ob=bpy.data.objects.new(label,data)
    scene.collection.objects.link(ob)
    ob.location=location
    point_at(ob,(0.,0.,.7))


tile()
bonbon()
sparkle('North glint',2.837,2.691,.608,.767,-.092,topaz)
sparkle('South glint',-2.83,-2.66,.491,.614,.103,glint)
sparkle('Tiny star',-2.90,2.43,.376,.438,.215,topaz)
area('Cream box',(-4.8,6.62,8.4),950,3.6,(1,.96,.915))
area('Ice bounce',(7.8,-1.4,8.6),362,6.0,(.88,.948,1.))
area('Gilded rim',(3.6,6.7,2.7),290,4.4,(1,.848,.66),1.0)
area('Sugar edge',(-8.2,2.3,4.2),315,4.8,(1,.934,.864),.71)
scene.world=bpy.data.worlds.new('Studio bounce')
scene.world.use_nodes=True
bg=scene.world.node_tree.nodes.get('Background')
bg.inputs['Color'].default_value=(.73,.835,1.,1.)
bg.inputs['Strength'].default_value=.385
cam=bpy.data.cameras.new("Square product lens")
camera=bpy.data.objects.new("Square product lens",cam)
scene.collection.objects.link(camera)
camera.location=(0,0,15)
point_at(camera,(0,0,0))
cam.type='ORTHO'
cam.ortho_scale=10.24
scene.camera=camera
scene.render.engine='CYCLES'
scene.cycles.device='CPU'
scene.cycles.samples=16 if args.size>=800 else 6
scene.cycles.max_bounces=4
scene.cycles.use_denoising=True
scene.cycles.use_adaptive_sampling=True
scene.render.threads_mode='FIXED'
scene.render.threads=2
scene.render.resolution_x=scene.render.resolution_y=args.size
scene.render.resolution_percentage=100
scene.render.film_transparent=True
scene.render.image_settings.file_format='PNG'
scene.render.image_settings.color_mode='RGBA'
scene.render.image_settings.color_depth='8'
scene.view_settings.view_transform='Khronos PBR Neutral'
scene.view_settings.exposure=.0
png=OUT/"Patch.png"
scene.render.filepath=str(png)
if args.blend:
    bpy.ops.wm.save_as_mainfile(filepath=str(OUT/"Patch.blend"))
bpy.ops.render.render(write_still=True)

if args.package:
    folder=OUT/"Patch.iconset"
    folder.mkdir(exist_ok=True)
    for points in (16,32,128,256,512):
        for scale in (1,2):
            n=points*scale
            suffix="" if scale==1 else "@2x"
            thumb=folder / f"icon_{points}x{points}{suffix}.png"
            subprocess.run(["/usr/bin/sips","-z",str(n),str(n),str(png),"--out",str(thumb)],check=True)
    subprocess.run(["/usr/bin/iconutil","--convert","icns","--output",str(OUT/"Patch.icns"),str(folder)],check=True)
