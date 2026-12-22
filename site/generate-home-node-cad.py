"""Export the home-node enclosure with CadQuery 2.6.1 (dimensions in mm)."""

from hashlib import sha256
import json
from pathlib import Path
import re
import struct
import sys

import cadquery as cq


OUT = Path(__file__).resolve().parent / 'public/showcase/assets'
record = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT / 'mocon-home-node-run.json'
run = json.loads(record.read_text(encoding='utf-8'))
values = re.fullmatch(
    r'宽\s*(\d+)\s*mm[，,]\s*深\s*(\d+)\s*mm[，,]\s*底壳高\s*(\d+)\s*mm[，,]\s*'
    r'散热槽\s*(\d+)\s*条[，,]\s*槽长\s*(\d+)\s*mm[，,]\s*'
    r'底壳\s*#([0-9a-fA-F]{6})[，,]\s*顶盖\s*#([0-9a-fA-F]{6})[，,]\s*饰边\s*#([0-9a-fA-F]{6})[。.]?',
    run['reply'].strip(),
)
if not values:
    raise ValueError('The Mocon reply must specify all enclosure dimensions and colors.')
width, depth, base_height, vent_count, vent_length = map(int, values.groups()[:5])
if not (126 <= width <= 146 and 88 <= depth <= 104 and 24 <= base_height <= 30
        and 8 <= vent_count <= 12 and 48 <= vent_length <= 62):
    raise ValueError('Mocon returned dimensions outside the allowed range for this enclosure.')
base_color, lid_color, trim_color = [cq.Color(*(byte / 255 for byte in bytes.fromhex(color)))
                                    for color in values.groups()[5:]]
lid_top = base_height + 9


def rounded_plate(width, depth, height, radius, z):
    return cq.Workplane('XY', origin=(0, 0, z)).box(
        width, depth, height, centered=(True, True, False)
    ).edges('|Z').fillet(radius)


base = rounded_plate(width, depth, base_height, 8, 0).edges('<Z').chamfer(1.5)
base = base.cut(rounded_plate(width - 6, depth - 6, base_height - 1, 5, 3))

# Rear I/O cutouts through the wall. Dimensions are for this concept assembly.
for x, port_width, port_height in [(-31, 17, 14), (0, 13, 8), (27, 11, 6)]:
    cutout = cq.Workplane('XY').box(port_width, 12, port_height).edges('|Y').fillet(1)
    base = base.cut(cutout.translate((x, 2 - depth / 2, 13)))

# Board standoffs with blind pilot holes. The base and bosses form one solid.
posts = [(x * (width / 2 - 17), y * (depth / 2 - 16)) for x in (-1, 1) for y in (-1, 1)]
base = base.union(cq.Workplane('XY', origin=(0, 0, 2.8)).pushPoints(posts).circle(3.8).extrude(7.2))
base = base.cut(cq.Workplane('XY', origin=(0, 0, 10)).pushPoints(posts).circle(1.4).extrude(-6))

seam = rounded_plate(width - 1, depth - 1, 1.6, 7.6, base_height)
seam = seam.cut(rounded_plate(width - 7, depth - 7, 2, 4.5, base_height - 0.2))
lid = rounded_plate(width, depth, 7.4, 8, base_height + 1.6).edges('>Z').chamfer(1.1)
lid = lid.cut(rounded_plate(width - 7, depth - 7, 5.4, 4.5, base_height + 1))
vents = range(8, 8 + 4 * vent_count, 4)
for x in vents:
    vent = cq.Workplane('XY', origin=(x, 1, lid_top - 4)).slot2D(vent_length, 2.15, 90).extrude(5)
    lid = lid.cut(vent)

wordmark = cq.Workplane('XY', origin=(-width / 4, 7, lid_top - 0.1)).text('Mocon', 10.6, 0.24, kind='bold')
mark = cq.Workplane('XY', origin=(-width / 4 - 15, -6, lid_top - 0.1)).slot2D(10, 1.8).extrude(0.24)
indicator = cq.Workplane('XY', origin=(width / 2 - 19, depth / 2 - 11, lid_top - 0.1)).circle(1.35).extrude(0.24)
lid = lid.cut(wordmark).cut(mark).cut(indicator)

assembly = cq.Assembly(name='Mocon Home Node')
assembly.add(base, name='Base with board mounts', color=base_color)
cover = cq.Assembly(name='Top assembly')
for shape, name, color in [
    (seam, 'Mint trim', trim_color),
    (lid, 'Vented lid', lid_color),
    (wordmark, 'Mocon wordmark', cq.Color(0.12, 0.22, 0.23)),
    (mark, 'Wordmark underline', cq.Color(0.14, 0.44, 0.34)),
    (indicator, 'Status light', cq.Color(0.34, 0.85, 0.65)),
]:
    cover.add(shape, name=name, color=color)
assembly.add(cover)

assert all(shape.isValid() for shape in assembly.toCompound().Solids())
assert len(base.solids().vals()) == len(lid.solids().vals()) == 1
for x in (-31, 0, 27):
    assert not base.val().isInside(cq.Vector(x, 1 - depth / 2, 13))
assert all(not lid.val().isInside(cq.Vector(x, 0, lid_top - 1)) for x in vents)
for x, y in posts:
    assert not base.val().isInside(cq.Vector(x, y, 7))
    assert base.val().isInside(cq.Vector(x + 2.8, y, 7))

step = OUT / 'mocon-home-node.step'
assembly.export(str(step))
loaded = cq.importers.importStep(str(step)).val()
assert loaded.isValid() and len(loaded.Solids()) == len(assembly.toCompound().Solids())
bounds = loaded.BoundingBox()
assert all(abs(actual - nominal) < 0.01 for actual, nominal in zip(
    (bounds.xlen, bounds.ylen, bounds.zlen), (width, depth, lid_top + 0.14)
))
glb = OUT / 'mocon-home-node.glb'
assembly.export(str(glb), tolerance=0.12, angularTolerance=0.2)

# CadQuery exports colors. Give the painted housing a matte finish in the browser.
data = glb.read_bytes()
size = struct.unpack_from('<I', data, 12)[0]
scene = json.loads(data[20:20 + size])
for material in scene['materials']:
    material['pbrMetallicRoughness'].update(metallicFactor=0.05, roughnessFactor=0.62)
metadata = json.dumps(scene, separators=(',', ':')).encode()
metadata += b' ' * (-len(metadata) % 4)
mesh = data[20 + size:]
glb.write_bytes(struct.pack('<4sIII4s', b'glTF', 2, 20 + len(metadata) + len(mesh), len(metadata), b'JSON') + metadata + mesh)
if 'sha256' in run:
    run['sha256'].update({path.name: sha256(path.read_bytes()).hexdigest() for path in (step, glb)})
    record.write_text(json.dumps(run, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
print(f'STEP readback passed: {width} × {depth} × {lid_top + 0.14:.2f} mm, solid geometry, I/O, vents and mounting pilots.')
