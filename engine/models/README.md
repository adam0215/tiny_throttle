# Aircraft and workshop

The game builds all six meshes in Blood. Each builder reserves a vertex stream and an index stream. A two-allocation budget catches unexpected growth during tests.

- `airframe.blood`, `rotor.blood` and `optics.blood` define the five-inch build.
- `whoop.blood`, `canopy.blood`, `drive.blood` and `electronics.blood` define the two guarded builds. Their motor centres, lens, rim and ground contact share the flight profile.
- `garage.blood` supplies the room, worktop and lamp. The tools and fittings are separate so they can cast onto the worktop. `bench.blood` maps the label atlas.

Use millimetres, +X forward, +Y left and +Z up. The propeller plane is zero. Each 52-byte vertex carries position, normal, four finish components and the shaft centre and signed motor number. Bench labels reuse the shaft fields for UV coordinates. Keep the two front assemblies last so the cockpit can draw a suffix of each material layer.

## Live editing

Run `blood run models.main > target/fleet.bin` to stream a Studio revision. It contains each drone ID in flight order followed by a little-endian 64-bit length and a complete FRO2 mesh. Studio validates all three records together. The game and the exporter use the same constructors.

Run `blood test engine/models` after edits. The aircraft fingerprints cover every bit of both vertex and index streams. The guarded builds use the bounded angle fits in [the shared survey functions](../workers/survey_angles.blood) to preserve the shape of the moulded lip and the finite-difference blade normals. The workshop fingerprints round positions to a micrometre and normal components to 1/128 while keeping all material, UV and index data exact. Separate checks cover clearance, the draw ranges, the reflection volume and the secondary-view silhouette. Review intended visual changes before updating fingerprints.
