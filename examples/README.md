# Optional Blender-to-glTF conversion

SYLAVIS does not parse `.blend` files and does not require Blender at runtime. Open the `.blend` file
in Blender, verify armature actions and material metallic/roughness values, and export as glTF 2.0
(`.glb` recommended for a self-contained asset, or `.gltf` with external resources). In the export
panel enable animations and skinning, use selected objects when appropriate, and ensure modifiers are
applied/baked if their result is required. Blender-only IK constraints, drivers, unapplied modifiers,
and procedural node shader graphs are not portable glTF features; bake animation/modifier results and
use Principled BSDF values before exporting. The importer should report such unsupported content as
warnings rather than silently claiming conversion.

Optional batch conversion (Blender installed separately):

```sh
blender --background character.blend --python examples/blender_to_gltf.py -- character.glb
```

The script uses Blender's built-in Khronos glTF exporter. It is a convenience, not a dependency of the
SYLAVIS core.
