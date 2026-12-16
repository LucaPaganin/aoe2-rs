# Sprite phase 2: work animations, resource art, scaffolding

Status: **design, prototype pending** (2026-12-16). Follows
[`sprite-pipeline.md`](sprite-pipeline.md) (phase 1, in the game since PR #17).
Luca asked for: workers that really chop, mine, forage, farm and build instead
of rocking; 3D art for trees, gold, stone and food so the world matches the
units; buildings that rise inside scaffolding; and fixes to building and ram
scale and to the rider and ram that walk with their back to the viewer.

The first part is written for a reader who does not know graphics
programming (Italian, on purpose: it is for the project owner). The rest is
the technical design in English like the other docs.

## 0. In parole semplici (per Luca)

### Come nasce un'immagine nel gioco, oggi

1. **Il gioco è una mappa piatta vista dall'alto**, fatta di caselle quadrate (tile). Il simulatore (`crates/sim`) sa solo dove sono le cose e cosa stanno facendo: "il lavoratore 12 sta raccogliendo dall'albero 40". Non sa nulla di grafica. Il client (`crates/client`) disegna.
2. **Gli sprite sono fotografie 2D.** Ogni personaggio è una serie di piccole immagini (frame). Con Blender fotografiamo il modello 3D da 5 direzioni (le altre 3 sono lo specchio) e per ogni direzione 4 frame di camminata. Un'immagine così si chiama *sprite sheet*, una "tavola" di frame.
3. **L'atlante** (`art.rs`): all'avvio il gioco incolla tutti gli sprite in una sola grande immagine (2048x2048 pixel), perché la scheda video disegna molto più veloce da una texture sola. Ci sono due copie dei personaggi, una per giocatore, perché il blu di squadra viene ricolorato (`sheets.rs`: cerca il blu e lo cambia). Per risparmiare spazio ritagliamo i margini trasparenti: oggi l'atlante è pieno al 33%.
4. **Fluidità** (`anim.rs`). La simulazione avanza 20 volte al secondo, lo schermo 60 o più. Il client disegna ogni unità *tra* le ultime due posizioni note (interpolazione), così il movimento è liscio. Il frame della camminata non dipende dal tempo ma dalla **distanza percorsa**: se il gruppo cammina piano, i piedi non scivolano. La direzione in cui guarda l'unità è smorzata, per non farla tremare quando gira.
5. **Pose procedurali** (`render.rs`, `draw_unit`). Sopra il frame il client aggiunge piccoli movimenti calcolati: un leggero rimbalzo mentre cammina, un respiro da fermo, un'inclinazione in avanti quando attacca (guidata dal tempo di ricarica dell'arma). **Questo è il "dondolio" che vedi quando i lavoratori raccolgono**: per ora, per raccogliere, il client inclina semplicemente lo sprite di camminata avanti e indietro. Non esiste un frame che mostri un'ascia che colpisce.
6. **Alberi, miniere, bacche** sono ancora dipinti dal codice (`art.rs`, funzioni `paint_*`), quindi hanno uno stile diverso dagli sprite 3D. **I cantieri** sono l'edificio finito mostrato a metà altezza (`draw_sprite_partial`, rivelato dal basso in base alla percentuale di avanzamento) più qualche linea di legno disegnata sopra (`draw_scaffold`).

### Cosa cambia con la fase 2

- **Azioni vere.** Oltre a camminare, un lavoratore avrà sequenze di frame dedicate: *tagliare* (ascia), *scavare* (piccone, per oro e pietra), *raccogliere bacche*, *zappare* (fattoria), *costruire* (martello). Si fanno in Blender con lo stesso modello e gli attrezzi in mano, nello stesso comando `build.py`. Nel client nasce un **"stato di animazione"** per unità: camminare, stare fermo, o lavorare con un certo tipo di lavoro. Lo stato si ricava dall'ordine che il simulatore ha dato all'unità (raccogli da un albero, costruisci questo cantiere...), quindi la logica di gioco non cambia di una riga. Il frame di lavoro avanza con il **tempo** (un ciclo ogni circa 0,8 s, sfasato per ogni lavoratore così non battono tutti insieme), non con la distanza. Se per un'azione non c'è ancora lo sprite, resta il dondolio attuale: niente si rompe a metà.
- **Risorse 3D.** Alberi (6 varianti), oro, pietra, bacche e campo di grano vengono da modelli CC0 resi dallo stesso Blender e con la stessa luce, quindi stesso stile. Ogni risorsa avrà 2-3 *stadi di esaurimento* (piena, mezza, quasi finita): il client sceglie lo stadio dalla quantità rimasta, che il simulatore già conosce.
- **Impalcature.** Un cantiere diventa una sequenza: (1) fondamenta, un rettangolo di terra battuta con qualche pietra, (2) l'edificio che sale dal basso dentro un'impalcatura di pali e assi, (3) a fine lavori l'impalcatura sfuma e resta l'edificio. L'impalcatura è un'immagine 3D per dimensione di footprint (1, 2 e 3 caselle), uguale per tutti gli edifici e non colorata per squadra, quindi costa pochissimo in atlante. Il client sceglie lo stadio dalla percentuale di avanzamento, che esiste già. Si aggiungono nuvolette di polvere con il sistema di particelle esistente (`fx.rs`).
- **Correzioni.** Tu hai notato che cavaliere e ariete sembrano camminare di spalle. Ho guardato le viste una per una: di lato (E) il cavaliere e il cavallo guardano giusto, e la vista frontale (S) del cavaliere è difficile da leggere perché il volto è coperto dai capelli e il cavallo è molto scorciato; l'ariete invece è tagliato ai bordi di lato (la testa di ferro esce dalla cella). Rifaccio le viste S/N di entrambi in modo che davanti e dietro si distinguano al primo sguardo (faccia e criniera del cavallo visibili davanti, coda dietro; testa di ferro dell'ariete sempre dentro la cella) e li verifico su una tavola di confronto. Gli edifici hanno porte più piccole di un uomo: va fissata una regola di scala unica (sezione 6).

### Cosa ti chiedo di guardare

Niente prima del prototipo. Costruisco **un solo caso completo**, il lavoratore che taglia un albero con albero 3D e stadi di esaurimento, lo metto nel gioco e ti mostro tutto con i numeri (spazio in atlante, leggibilità a zoom 1.0). Se funziona, produco il resto con lo stesso metodo.

## 1. Goals and non-goals

Goals: readable actions at zoom 1.0 and 1.5; one visual style for units, world
and buildings; everything re-runnable from `manifest.toml`; no change to the sim
or its determinism; wasm build unaffected.

Non-goals (later): soldier attack and death rows, 8-frame walk, terrain art,
weather, new unit kinds, sounds.

## 2. Client logic today (facts, from the code)

- `anim.rs::update` derives, per unit and per frame: interpolated position
  (`prev`/`cur` tick positions, `alpha`), `moving` (still-tick counter),
  `walk` phase advanced by distance (`advance_phase`, `cycle_len`), smoothed
  heading and `dir8` with hysteresis, `gait` blend.
- `render.rs::draw_unit` picks `(sprite, flip)` from `Art::unit(kind, owner,
  dir8, facing_left, frame)`, then adds a `Pose` (bob/sway/squash) or, while
  `attacking`/`gathering`/`building`, a lean and lunge driven by `e.cooldown`
  or `get_time()`.
- `art.rs`: one `Packer` atlas, per-player copies of sheet frames recoloured by
  `sheets.rs::recolor`; resources from `paint_tree`/`paint_*` variants chosen by
  entity id; buildings via `BUILDING_SHEETS`.
- Under construction: `draw_building` draws the finished sprite clipped from the
  bottom by `0.12 + 0.88 * progress` plus `draw_scaffold` lines.

## 3. New client logic

1. **Animation state.** `UnitAnim` gains `action: Action` with
   `Action::{Walk, Idle, Work(WorkKind)}` and `WorkKind::{Chop, Mine, Forage, Farm, Build}`.
   `anim::update` fills it from `Entity::order` (`Order::Gather { resource,
   returning: false, .. }` and the node kind, `Order::Build`) only while the
   unit is not moving; the sim is not touched.
2. **Time-based frame.** Work frames advance with accumulated game time
   (`dt` scaled by game speed, paused when the game is paused), one loop per
   `WORK_CYCLE` seconds plus a per-entity offset (`id * 0.37`). Walk keeps its
   distance-based phase.
3. **Sheets by action.** `sheets.rs` loads `assets/units/<unit>_<action>_<view>.png`
   (same strip format, N frames per strip, `walk` keeps the existing name).
   `Art::unit` takes the action; if `(kind, action)` has no sheet it falls back
   to walk plus the current procedural lean, so work can land one action at a
   time.
4. **Resource stages.** `Art::node(kind, id, stage)` with `stage` from
   `amount / initial_amount` (full, half, low). No sim change.
5. **Construction stages.** `draw_building` for an incomplete building:
   foundation sprite below ~12%, finished sprite revealed by progress
   (existing clip), scaffold sprite of the footprint size drawn over it and
   faded out between 85% and 100%; dust particles from `fx.rs` while a builder
   is working. Scaffold and foundation sprites are team-neutral (one copy).
6. **Atlas.** Budget measured in the prototype before production (section 7).
   Fallback options, in order: fewer frames/views for work strips; a
   team-colour mask instead of per-player copies; 4096 atlas on desktop only.

## 4. Pipeline additions (`tools/blender`)

- `[unit.worker]` gets `actions = { chop = {...}, mine = {...}, ... }`: clip
  (an existing Quaternius clip, or a short pose table for the arm bones), the
  tool attached to the hand bone (Medieval Weapons: axe, hammer; pickaxe built
  from primitives), frame count and loop range. `build.py render worker`
  writes the new strips.
- `[node.<name>]` entries (trees, ore, bushes): source model, `stages`
  (scale/mesh swaps for depletion), variants. New `nodes.py`, same camera and
  light as buildings but the unit camera angle.
- `[scaffold.<size>]` entries: assembled from primitives in `recipes.py`
  (poles, planks, ladder, rope, material pile), rendered with the building
  projection of `buildings.py`.
- Fix list: rider yaw relative to the horse, ram cell/figure size, building
  scale contract.

## 5. Sources

Existing CC0 packs already in the manifest cover tools (Medieval Weapons: axe,
hammer), bushes and crops (Crops pack), rocks (Village pack). Trees are not
yet covered: the next step is to find a CC0 low-poly tree pack on OpenGameArt
(only hosts already allowed) and add it with its sha256. Gold is a rock with
gold nuggets built from primitives. Nothing downloaded is committed.

## 6. Scale contract (fix for building and ram size)

One tile is 2.15 m (a 1.75 m unit is 104 px of a 128 px tile). Buildings must
read at that scale: a door is at least 1.1x the height of a unit in the same
image, and a building never exceeds its footprint by more than one tile of
overhang above. `buildings.py` gets a per-building `scale_to_door` or
`tile_m` so each building is judged by its door and not by its bounding box;
props (barrels, crates) use real sizes. The ram's cell grows if the figure
touches the cell edge in any view (checked automatically).

## 7. Acceptance criteria

1. **Readable.** At zoom 1.0 a viewer can tell chop, mine, forage, farm and build
   apart on a contact sheet of the in-game crop (judged by Luca on the preview).
2. **Style.** Units, trees, ore, bushes and scaffolds share light and camera;
   mean brightness of each within +-15% of the soldier's.
3. **Atlas.** At most 70% used at 2048 with no 4096 fallback, measured by the
   existing atlas test (extended to cover the new sheets).
4. **No regressions.** Sim and AI tests unchanged, `cargo clippy` with
   `-D warnings`, wasm build, no new `unwrap` on missing sheets (fallback path
   tested).
5. **Fixes.** Front and back of the rider and the ram can be told apart at a
   glance in the S and N views (rider's face and the horse's head toward the
   viewer in S, tail in N; checked on a contact sheet at game size); ram has at
   least 4 px of margin in every cell; door height >= 1.1x soldier height for
   every building.
6. **Reproducible.** `build.py render all` regenerates everything; CC0 check
   passes for every new source.
7. **Team colour.** Worker work sheets keep 3-30% team-keyed pixels; scaffolds
   and resources contain none.

## 8. Plan and gates

1. This design (done) and the prototype of one case: worker chopping with a 3D
   tree and its stages, in the game. **Gate G1:** criteria 1-4 on this case,
   with measured atlas cost for the whole worker action set extrapolated from it.
2. Fixes (rider, ram, building scale), because they are cheap and visible.
3. Remaining worker actions, then resources (ore, bushes, farm), then
   scaffolding. **Gate G2:** a full preview played by Luca.
4. Production of everything, docs, PR.
