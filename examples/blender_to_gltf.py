#!/usr/bin/env python3
"""Optional Blender batch conversion helper; core SYLAVIS does not depend on Blender.

Usage: blender --background input.blend --python examples/blender_to_gltf.py -- output.glb
"""
import bpy
import sys

args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
if len(args) != 1:
    raise SystemExit("expected exactly one output .gltf or .glb path after --")
output = args[0]
if not output.lower().endswith((".gltf", ".glb")):
    raise SystemExit("output must end in .gltf or .glb")
# Record source-only constructs that glTF cannot represent before the exporter bakes or omits them.
warnings = []
for obj in bpy.context.scene.objects:
    if obj.constraints:
        warnings.append(f"{obj.name}: {len(obj.constraints)} object constraints (including IK where present) are not retained as live constraints; bake to animation")
    if obj.animation_data and (obj.animation_data.drivers or obj.animation_data.nla_tracks):
        warnings.append(f"{obj.name}: drivers/NLA may not round-trip; bake actions before export")
    if obj.modifiers:
        warnings.append(f"{obj.name}: {len(obj.modifiers)} modifiers; export_apply bakes evaluated geometry, modifier stacks are lost")
for material in bpy.data.materials:
    if material.use_nodes:
        unsupported = [node.bl_idname for node in material.node_tree.nodes if node.type not in {"BSDF_PRINCIPLED", "OUTPUT_MATERIAL", "TEX_IMAGE", "TEX_COORD", "MAPPING", "NORMAL_MAP"}]
        if unsupported:
            warnings.append(f"material {material.name}: node shader constructs not represented by glTF PBR: {', '.join(sorted(set(unsupported)))}")
# Export visible scene objects, apply modifiers, retain armatures, skinning, animation,
# and metallic/roughness materials in the Khronos glTF 2.0 interchange format.
bpy.ops.export_scene.gltf(
    filepath=output,
    export_format="GLB" if output.lower().endswith(".glb") else "GLTF_SEPARATE",
    use_selection=False,
    export_apply=True,
    export_skins=True,
    export_animations=True,
    export_materials="EXPORT",
    export_image_format="AUTO",
)
if warnings:
    report_path = output + ".warnings.txt"
    with open(report_path, "w", encoding="utf-8") as report:
        report.write("Source features not preserved as live glTF constructs:\n")
        report.write("\n".join(f"- {warning}" for warning in warnings))
        report.write("\n")
    print(f"glTF conversion warnings written to {report_path}")
