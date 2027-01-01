# West coast rock

Use metres and full extents. `Scene.stone` pairs a visible solid with its flight contacts. Choose `Skerry` for smooth backs, `Plucked` for joint blocks, `Boulder` for rolled stones or `Rubble` for broken edges. Finish 21 carries mineral colour. Stone profiles add the `OUTCROP` treatment. Use a block with the same finish for dressed steps and quay caps. They keep the mineral grains without growing turf or inheriting joints from the hillside.

## From ridge to waterline

1. Overlap [slabs](outcrops.blood) along the regional strike. A shared, warped joint field cuts across adjacent slabs. The up-ice shoulder rises gradually and the lee face breaks steeply. The southwest ice direction is a scene choice. See [SGU's glacial landforms](https://www.sgu.se/globalassets/produkter/handledning-for-jordartsgeologiska-kartor-och-databaser-over-sverige.pdf#page=28) and [the joint sets at Hunnebo](https://www.sgu.se/om-geologi/sevard-geologi/bjuralvens-karstlandskap---geologiskt-arv-2014/geologiskt-arv-2014/hunnebo-klovor/).
2. Pass a directed shoreline to [ledges](ledges.blood) with land on the left. It brackets sea level within four metres on either side and bisects on the flight triangles. Keep a separate seed per reach. The upper sheets emerge along the slope and the toe follows the local depth.
3. Put `shingle` in sheltered pockets. Give the centre, two radii, heading in radians and a seed. Four size classes fill gaps from coarse to fine. The creek uses its own water level and its steeper bank normals.
4. Check the centre and the broken corner with a clearance sweep. [The profile](mesh_stone.blood) projects cube rays onto a rounded intersection of joint planes. Contact columns sample that same solid in both directions. Their oriented boxes approximate the curve between sample points. Grass and heather are soft.

## Breaking waves

[Thebaudeau et al., section 3.2, equations 1 and 2](https://www.tara.tcd.ie/tara8/server/api/core/bitstreams/45ba1d90-7e77-4ed7-bedc-5be0b605e9d2/content#page=5) give Trenhaile's threshold law. [The survey](geology.blood) takes one three-metre transect towards the incident waves. With offshore depth `d`, slope `m` and storm wave height `H` it uses

- Breaking height `Hb = min(H, 0.78 d)` and surf width `W = Hb / (0.78 max(m, 0.01))`.
- Surf stress `S = 0.5 × 1.025 × 9.81 × (Hb / 0.78) × exp(−0.01 W)` in kPa.
- Retreat `R = 0.028 max(S − (3.8 − 2.7 seam), 0)` in metres. Multiply by slope and taper through the splash zone to lower the bed.

Storm heights of 1.31 m at Varvet and 1.78 m at Skäret, attenuation, resistance and accumulated wave exposure are art controls. This is a fixed landform at scene construction. No erosion runs in the flight loop.

## Surface checks

[Regional geology](https://resource.sgu.se/dokument/publikation/gk/gk3rapport/gk3-rapport.pdf#page=16) and photographs from Vrångö, Orust, Tjörn, Lysekil and Smögen informed the grey banded gneiss at Varvet and the warmer feldspar at Skäret. [Ramsvikslandet](https://www.lansstyrelsen.se/vastra-gotaland/besoksmal/naturreservat/ramsvikslandet.html) and [Stångehuvud](https://stangehuvud.se/Klippstrand07.htm) show how exposed rock, coastal vegetation and lichen meet.

A loose stone also shades its own lower rim. The [diffuse ground view factor](https://pvpmc.sandia.gov/modeling-guide/1-weather-design-inputs/plane-of-array-poa-irradiance/calculating-poa-irradiance/poa-ground-reflected/) is half of one minus the cosine between the two surface normals. We taper this estimate with the projected area of a circular patch beneath the stone, R² / (R² + h²), where h is clearance along the bank normal. This keeps reflected water light from filling a closed gap beyond the central contact atlas.

Use `TT_DEBUG=2` for striations and the normals of the three projections, `3` for roughness and `7` for contacts. Examine the wet belt at grazing angles. Check roots against the soil line above spray. The signed water depth also captures up to eight metres of dry bank. In Bergrummet, inspect `fracture` for mineral relief and seepage without coastal lichen.

```sh
TT_WORLD=varvet scripts/fly --gallery gneiss,brink,cut,shingle
TT_WORLD=skaret scripts/fly --gallery granite,strand,crown,swell,stones,sedge
TT_WORLD=appelbacken scripts/fly --gallery brook,wall
```

## Flight check on Apple M1

Use `TT_WORLD=skaret TT_LAPS=1 scripts/fly --bench` and `scripts/lab budget target/frames.json`. The table shows one release lap per site at 2560 × 1440, 4× MSAA. The timer waited for GPU completion for 600 frames after 60 warmup frames. Compare both columns with 14.29 ms for 70 Hz and 16.67 ms for 60 Hz.

| Site | Mean (ms) | p95 (ms) |
| --- | ---: | ---: |
| Varvet | 11.96 | 13.96 |
| Skäret | 12.55 | 15.34 |
| Äppelbacken | 11.01 | 13.85 |
| Bergrummet | 11.78 | 13.52 |

For a close pass, run `TT_WORLD=varvet scripts/fly --stability gneiss`. The tapered layers of dark mica and the lighter quartz and feldspar should thin out with distance. In the residual image, red indicates values outside the local luminance range. Also check Skäret's `granite` and `tide` views.
