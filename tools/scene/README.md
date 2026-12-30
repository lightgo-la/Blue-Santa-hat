# Winter scene renders

The tree, the hearth, the sleigh frames and the night backdrop in `static/scene/` were rendered in Blender (Cycles, `bpy`) by these scripts.
Every downloaded source is CC0.

| Source | Used for |
| --- | --- |
| Poly Haven `fir_sapling_medium`, `pine_bark` | Tree branches and trunk, garland, wreath |
| Poly Haven `church_bricks_03`, `japanese_stone_wall`, `dark_wooden_planks` | Hearth |
| Poly Haven `velour_velvet`, `knitted_fleece` | Santa hats, stockings, sack |
| Poly Haven `stierberg_sunrise`, `rogland_clear_night`, `snowy_hillside` | Night backdrop and lighting |
| Quaternius "Stag" (poly.pizza) | Reindeer body and gallop |

The fire is a small 2D fluid simulation (`fire.py`).

Run order, with `WORK` as an empty folder that contains a copy of these scripts in `WORK/work`:

1. `fetch.py WORK` downloads the Poly Haven textures. Put the fir model in `WORK/fir` and the stag in `WORK/glb` by hand.
2. `fire.py WORK`, then `bg.py WORK`.
3. `tree.py WORK final`, `hearth.py WORK final`, `sleigh.py WORK final 0 1 2 3 4 5 6 7 8 9 10 11`.
4. `web_assets.py WORK/out static/scene` crops and compresses everything, paints Rudolph's nose and builds the light layers.
