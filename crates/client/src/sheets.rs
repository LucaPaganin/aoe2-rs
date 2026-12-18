//! Hand-made (or AI-assisted) unit sprite sheets that replace the procedural
//! painters in `art.rs` where they exist. Format and pipeline: `docs/sprites.md`.
//!
//! Sheets are normalized by `examples/import_sheet.rs`: one row of walk
//! frames, square cells (`CELL` px, or bigger for wide units) at `SHEET_PPU`, feet on row `foot_y(cell)`,
//! team colour painted as saturated blue. They are embedded in the binary
//! (`include_bytes!`) so the browser build needs no file access.

use macroquad::prelude::*;
use realms_sim::{BuildingKind, NodeKind, UnitKind};

use crate::art::{player_rgb, C};

/// Sheet pixels per tile (the atlas uses `art::PPU`, half of this).
pub const SHEET_PPU: f32 = 128.0;
pub const CELL: usize = 160;

/// The five drawn views; the three west-facing ones are mirrors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum View {
    S,
    SE,
    E,
    NE,
    N,
}

impl View {
    pub const ALL: [View; 5] = [View::S, View::SE, View::E, View::NE, View::N];

    /// View and horizontal flip for a facing in eighths of a turn
    /// (0 = south/towards the camera, counter-clockwise on screen: 2 = east).
    pub fn from_dir8(d: u8) -> (View, bool) {
        match d % 8 {
            0 => (View::S, false),
            1 => (View::SE, false),
            2 => (View::E, false),
            3 => (View::NE, false),
            4 => (View::N, false),
            5 => (View::NE, true),
            6 => (View::E, true),
            _ => (View::SE, true),
        }
    }
}

/// Every sheet that exists. Add a line when a new view is imported.
pub const SHEETS: &[(UnitKind, View, &[u8])] = &[
    (
        UnitKind::Soldier,
        View::S,
        include_bytes!("../../../assets/units/soldier_s.png"),
    ),
    (
        UnitKind::Soldier,
        View::SE,
        include_bytes!("../../../assets/units/soldier_se.png"),
    ),
    (
        UnitKind::Soldier,
        View::E,
        include_bytes!("../../../assets/units/soldier_e.png"),
    ),
    (
        UnitKind::Soldier,
        View::NE,
        include_bytes!("../../../assets/units/soldier_ne.png"),
    ),
    (
        UnitKind::Soldier,
        View::N,
        include_bytes!("../../../assets/units/soldier_n.png"),
    ),
    (
        UnitKind::Worker,
        View::S,
        include_bytes!("../../../assets/units/worker_s.png"),
    ),
    (
        UnitKind::Worker,
        View::SE,
        include_bytes!("../../../assets/units/worker_se.png"),
    ),
    (
        UnitKind::Worker,
        View::E,
        include_bytes!("../../../assets/units/worker_e.png"),
    ),
    (
        UnitKind::Worker,
        View::NE,
        include_bytes!("../../../assets/units/worker_ne.png"),
    ),
    (
        UnitKind::Worker,
        View::N,
        include_bytes!("../../../assets/units/worker_n.png"),
    ),
    (
        UnitKind::Archer,
        View::S,
        include_bytes!("../../../assets/units/archer_s.png"),
    ),
    (
        UnitKind::Archer,
        View::E,
        include_bytes!("../../../assets/units/archer_e.png"),
    ),
    (
        UnitKind::Archer,
        View::NE,
        include_bytes!("../../../assets/units/archer_ne.png"),
    ),
    (
        UnitKind::Archer,
        View::N,
        include_bytes!("../../../assets/units/archer_n.png"),
    ),
    (
        UnitKind::Archer,
        View::SE,
        include_bytes!("../../../assets/units/archer_se.png"),
    ),
    (
        UnitKind::Pikeman,
        View::S,
        include_bytes!("../../../assets/units/pikeman_s.png"),
    ),
    (
        UnitKind::Pikeman,
        View::SE,
        include_bytes!("../../../assets/units/pikeman_se.png"),
    ),
    (
        UnitKind::Pikeman,
        View::E,
        include_bytes!("../../../assets/units/pikeman_e.png"),
    ),
    (
        UnitKind::Pikeman,
        View::NE,
        include_bytes!("../../../assets/units/pikeman_ne.png"),
    ),
    (
        UnitKind::Pikeman,
        View::N,
        include_bytes!("../../../assets/units/pikeman_n.png"),
    ),
    (
        UnitKind::Rider,
        View::S,
        include_bytes!("../../../assets/units/rider_s.png"),
    ),
    (
        UnitKind::Rider,
        View::SE,
        include_bytes!("../../../assets/units/rider_se.png"),
    ),
    (
        UnitKind::Rider,
        View::E,
        include_bytes!("../../../assets/units/rider_e.png"),
    ),
    (
        UnitKind::Rider,
        View::NE,
        include_bytes!("../../../assets/units/rider_ne.png"),
    ),
    (
        UnitKind::Rider,
        View::N,
        include_bytes!("../../../assets/units/rider_n.png"),
    ),
    (
        UnitKind::Scout,
        View::S,
        include_bytes!("../../../assets/units/scout_s.png"),
    ),
    (
        UnitKind::Scout,
        View::SE,
        include_bytes!("../../../assets/units/scout_se.png"),
    ),
    (
        UnitKind::Scout,
        View::E,
        include_bytes!("../../../assets/units/scout_e.png"),
    ),
    (
        UnitKind::Scout,
        View::NE,
        include_bytes!("../../../assets/units/scout_ne.png"),
    ),
    (
        UnitKind::Scout,
        View::N,
        include_bytes!("../../../assets/units/scout_n.png"),
    ),
    (
        UnitKind::Ram,
        View::S,
        include_bytes!("../../../assets/units/ram_s.png"),
    ),
    (
        UnitKind::Ram,
        View::SE,
        include_bytes!("../../../assets/units/ram_se.png"),
    ),
    (
        UnitKind::Ram,
        View::E,
        include_bytes!("../../../assets/units/ram_e.png"),
    ),
    (
        UnitKind::Ram,
        View::NE,
        include_bytes!("../../../assets/units/ram_ne.png"),
    ),
    (
        UnitKind::Ram,
        View::N,
        include_bytes!("../../../assets/units/ram_n.png"),
    ),
];

/// Every building image that exists (one per kind, no views, imported with
/// `import_sheet --building SIZE`). The painter in `art.rs` is used for the
/// kinds not listed. Add a line when one is imported.
pub const BUILDING_SHEETS: &[(BuildingKind, &[u8])] = &[
    (
        BuildingKind::TownHall,
        include_bytes!("../../../assets/units/building_townhall.png"),
    ),
    (
        BuildingKind::House,
        include_bytes!("../../../assets/units/building_house.png"),
    ),
    (
        BuildingKind::Barracks,
        include_bytes!("../../../assets/units/building_barracks.png"),
    ),
    (
        BuildingKind::LumberCamp,
        include_bytes!("../../../assets/units/building_lumbercamp.png"),
    ),
    (
        BuildingKind::Mill,
        include_bytes!("../../../assets/units/building_mill.png"),
    ),
    (
        BuildingKind::MiningCamp,
        include_bytes!("../../../assets/units/building_miningcamp.png"),
    ),
    (
        BuildingKind::Smithy,
        include_bytes!("../../../assets/units/building_smithy.png"),
    ),
    (
        BuildingKind::Stable,
        include_bytes!("../../../assets/units/building_stable.png"),
    ),
    (
        BuildingKind::SiegeWorkshop,
        include_bytes!("../../../assets/units/building_siegeworkshop.png"),
    ),
    (
        BuildingKind::Farm,
        include_bytes!("../../../assets/units/building_farm.png"),
    ),
    (
        BuildingKind::Tower,
        include_bytes!("../../../assets/units/building_watchtower.png"),
    ),
];

/// Decodes a PNG and recolours its team blue for one player.
fn decode(png: &[u8], player: u8) -> (usize, usize, Vec<C>) {
    let img = Image::from_file_with_format(png, Some(ImageFormat::Png)).expect("bad sprite sheet");
    let team = player_rgb(player);
    let px = img
        .get_image_data()
        .iter()
        .map(|p| {
            let c = [
                p[0] as f32 / 255.0,
                p[1] as f32 / 255.0,
                p[2] as f32 / 255.0,
                p[3] as f32 / 255.0,
            ];
            recolor(c, team)
        })
        .collect();
    (img.width as usize, img.height as usize, px)
}

/// Halves the `cw`×`h` block of `px` (row length `w`) starting at column `x0`
/// to RGBA8 at the atlas resolution, with a 2x2 box filter on premultiplied alpha.
fn halve(px: &[C], w: usize, x0: usize, cw: usize, h: usize) -> Vec<u8> {
    let (hw, hh) = (cw / 2, h / 2);
    let mut out = vec![0u8; hw * hh * 4];
    for y in 0..hh {
        for x in 0..hw {
            let mut acc = [0.0f32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let p = px[(y * 2 + dy) * w + x0 + x * 2 + dx];
                for i in 0..3 {
                    acc[i] += p[i] * p[3];
                }
                acc[3] += p[3];
            }
            let o = (y * hw + x) * 4;
            if acc[3] > 0.0 {
                for i in 0..3 {
                    out[o + i] = ((acc[i] / acc[3]).clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            }
            out[o + 3] = (acc[3] / 4.0 * 255.0).round() as u8;
        }
    }
    out
}

/// Frames of a decoded sheet, recoloured for one player, as RGBA8 at the
/// atlas resolution (`art::PPU`), each `cell / 2` px square, plus the cell
/// size in sheet pixels. Cells are square, so the sheet's height is the cell
/// size: `CELL` for foot units, bigger for riders and siege (`--cell`).
pub fn frames(png: &[u8], player: u8) -> (usize, Vec<Vec<u8>>) {
    let (w, h, px) = decode(png, player);
    assert!(
        h >= CELL && h % 8 == 0 && w % h == 0,
        "bad sheet size {w}x{h}"
    );
    let frames = (0..w / h).map(|f| halve(&px, w, f * h, h, h)).collect();
    (h, frames)
}

/// Scaffolding images by footprint size (tiles): same for every player.
pub const SCAFFOLD_IMAGES: &[(i32, &[u8])] = &[
    (
        2,
        include_bytes!("../../../assets/units/building_scaffold_2.png"),
    ),
    (
        3,
        include_bytes!("../../../assets/units/building_scaffold_3.png"),
    ),
];

/// Women of the worker kind (variant 1, chosen by entity id): same animations.
pub const SHEETS_ALT: &[(UnitKind, View, &[u8])] = &[
    (
        UnitKind::Worker,
        View::S,
        include_bytes!("../../../assets/units/workerf_s.png"),
    ),
    (
        UnitKind::Worker,
        View::SE,
        include_bytes!("../../../assets/units/workerf_se.png"),
    ),
    (
        UnitKind::Worker,
        View::E,
        include_bytes!("../../../assets/units/workerf_e.png"),
    ),
    (
        UnitKind::Worker,
        View::NE,
        include_bytes!("../../../assets/units/workerf_ne.png"),
    ),
    (
        UnitKind::Worker,
        View::N,
        include_bytes!("../../../assets/units/workerf_n.png"),
    ),
];

pub const WORK_SHEETS_ALT: &[(UnitKind, WorkKind, View, &[u8])] = &[
    (
        UnitKind::Worker,
        WorkKind::Chop,
        View::S,
        include_bytes!("../../../assets/units/workerf_chop_s.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Chop,
        View::SE,
        include_bytes!("../../../assets/units/workerf_chop_se.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Chop,
        View::E,
        include_bytes!("../../../assets/units/workerf_chop_e.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Chop,
        View::NE,
        include_bytes!("../../../assets/units/workerf_chop_ne.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Chop,
        View::N,
        include_bytes!("../../../assets/units/workerf_chop_n.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Mine,
        View::S,
        include_bytes!("../../../assets/units/workerf_mine_s.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Mine,
        View::SE,
        include_bytes!("../../../assets/units/workerf_mine_se.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Mine,
        View::E,
        include_bytes!("../../../assets/units/workerf_mine_e.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Mine,
        View::NE,
        include_bytes!("../../../assets/units/workerf_mine_ne.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Mine,
        View::N,
        include_bytes!("../../../assets/units/workerf_mine_n.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Forage,
        View::S,
        include_bytes!("../../../assets/units/workerf_forage_s.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Forage,
        View::SE,
        include_bytes!("../../../assets/units/workerf_forage_se.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Forage,
        View::E,
        include_bytes!("../../../assets/units/workerf_forage_e.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Forage,
        View::NE,
        include_bytes!("../../../assets/units/workerf_forage_ne.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Forage,
        View::N,
        include_bytes!("../../../assets/units/workerf_forage_n.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Farm,
        View::S,
        include_bytes!("../../../assets/units/workerf_farm_s.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Farm,
        View::SE,
        include_bytes!("../../../assets/units/workerf_farm_se.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Farm,
        View::E,
        include_bytes!("../../../assets/units/workerf_farm_e.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Farm,
        View::NE,
        include_bytes!("../../../assets/units/workerf_farm_ne.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Farm,
        View::N,
        include_bytes!("../../../assets/units/workerf_farm_n.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Build,
        View::S,
        include_bytes!("../../../assets/units/workerf_build_s.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Build,
        View::SE,
        include_bytes!("../../../assets/units/workerf_build_se.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Build,
        View::E,
        include_bytes!("../../../assets/units/workerf_build_e.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Build,
        View::NE,
        include_bytes!("../../../assets/units/workerf_build_ne.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Build,
        View::N,
        include_bytes!("../../../assets/units/workerf_build_n.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Carry,
        View::S,
        include_bytes!("../../../assets/units/workerf_carry_s.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Carry,
        View::SE,
        include_bytes!("../../../assets/units/workerf_carry_se.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Carry,
        View::E,
        include_bytes!("../../../assets/units/workerf_carry_e.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Carry,
        View::NE,
        include_bytes!("../../../assets/units/workerf_carry_ne.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Carry,
        View::N,
        include_bytes!("../../../assets/units/workerf_carry_n.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryFood,
        View::S,
        include_bytes!("../../../assets/units/workerf_carry_food_s.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryFood,
        View::SE,
        include_bytes!("../../../assets/units/workerf_carry_food_se.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryFood,
        View::E,
        include_bytes!("../../../assets/units/workerf_carry_food_e.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryFood,
        View::NE,
        include_bytes!("../../../assets/units/workerf_carry_food_ne.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryFood,
        View::N,
        include_bytes!("../../../assets/units/workerf_carry_food_n.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryGold,
        View::S,
        include_bytes!("../../../assets/units/workerf_carry_gold_s.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryGold,
        View::SE,
        include_bytes!("../../../assets/units/workerf_carry_gold_se.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryGold,
        View::E,
        include_bytes!("../../../assets/units/workerf_carry_gold_e.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryGold,
        View::NE,
        include_bytes!("../../../assets/units/workerf_carry_gold_ne.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryGold,
        View::N,
        include_bytes!("../../../assets/units/workerf_carry_gold_n.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryStone,
        View::S,
        include_bytes!("../../../assets/units/workerf_carry_stone_s.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryStone,
        View::SE,
        include_bytes!("../../../assets/units/workerf_carry_stone_se.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryStone,
        View::E,
        include_bytes!("../../../assets/units/workerf_carry_stone_e.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryStone,
        View::NE,
        include_bytes!("../../../assets/units/workerf_carry_stone_ne.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryStone,
        View::N,
        include_bytes!("../../../assets/units/workerf_carry_stone_n.png"),
    ),
];

/// What a worker is doing with its hands; picks the work sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum WorkKind {
    Chop,
    Mine,
    Forage,
    Farm,
    Build,
    /// Walking with a load in the arms (4 frames like the walk sheet, same phase).
    Carry,
    CarryFood,
    CarryGold,
    CarryStone,
    /// Sword blow: frame 0 is the blow landing, the strip then plays over the attack cooldown.
    Attack,
    /// Fall and lie still (east view only; corpses are drawn from the side).
    Death,
    /// Standing still: a slow loop (breathing, head and tail of the horse) for units that have one.
    Idle,
}

/// Work strips (`tools/blender`, `[unit.*.actions.*]`): kind, work, view.
/// A unit without an entry for its work keeps the procedural lean.
pub const WORK_SHEETS: &[(UnitKind, WorkKind, View, &[u8])] = &[
    (
        UnitKind::Soldier,
        WorkKind::Attack,
        View::S,
        include_bytes!("../../../assets/units/soldier_attack_s.png"),
    ),
    (
        UnitKind::Soldier,
        WorkKind::Attack,
        View::SE,
        include_bytes!("../../../assets/units/soldier_attack_se.png"),
    ),
    (
        UnitKind::Soldier,
        WorkKind::Attack,
        View::E,
        include_bytes!("../../../assets/units/soldier_attack_e.png"),
    ),
    (
        UnitKind::Soldier,
        WorkKind::Attack,
        View::NE,
        include_bytes!("../../../assets/units/soldier_attack_ne.png"),
    ),
    (
        UnitKind::Soldier,
        WorkKind::Attack,
        View::N,
        include_bytes!("../../../assets/units/soldier_attack_n.png"),
    ),
    (
        UnitKind::Soldier,
        WorkKind::Death,
        View::E,
        include_bytes!("../../../assets/units/soldier_death_e.png"),
    ),
    (
        UnitKind::Pikeman,
        WorkKind::Attack,
        View::S,
        include_bytes!("../../../assets/units/pikeman_attack_s.png"),
    ),
    (
        UnitKind::Pikeman,
        WorkKind::Attack,
        View::SE,
        include_bytes!("../../../assets/units/pikeman_attack_se.png"),
    ),
    (
        UnitKind::Pikeman,
        WorkKind::Attack,
        View::E,
        include_bytes!("../../../assets/units/pikeman_attack_e.png"),
    ),
    (
        UnitKind::Pikeman,
        WorkKind::Attack,
        View::NE,
        include_bytes!("../../../assets/units/pikeman_attack_ne.png"),
    ),
    (
        UnitKind::Pikeman,
        WorkKind::Attack,
        View::N,
        include_bytes!("../../../assets/units/pikeman_attack_n.png"),
    ),
    (
        UnitKind::Pikeman,
        WorkKind::Death,
        View::E,
        include_bytes!("../../../assets/units/pikeman_death_e.png"),
    ),
    (
        UnitKind::Archer,
        WorkKind::Attack,
        View::S,
        include_bytes!("../../../assets/units/archer_attack_s.png"),
    ),
    (
        UnitKind::Archer,
        WorkKind::Attack,
        View::SE,
        include_bytes!("../../../assets/units/archer_attack_se.png"),
    ),
    (
        UnitKind::Archer,
        WorkKind::Attack,
        View::E,
        include_bytes!("../../../assets/units/archer_attack_e.png"),
    ),
    (
        UnitKind::Archer,
        WorkKind::Attack,
        View::NE,
        include_bytes!("../../../assets/units/archer_attack_ne.png"),
    ),
    (
        UnitKind::Archer,
        WorkKind::Attack,
        View::N,
        include_bytes!("../../../assets/units/archer_attack_n.png"),
    ),
    (
        UnitKind::Archer,
        WorkKind::Death,
        View::E,
        include_bytes!("../../../assets/units/archer_death_e.png"),
    ),
    (
        UnitKind::Rider,
        WorkKind::Attack,
        View::S,
        include_bytes!("../../../assets/units/rider_attack_s.png"),
    ),
    (
        UnitKind::Rider,
        WorkKind::Attack,
        View::SE,
        include_bytes!("../../../assets/units/rider_attack_se.png"),
    ),
    (
        UnitKind::Rider,
        WorkKind::Attack,
        View::E,
        include_bytes!("../../../assets/units/rider_attack_e.png"),
    ),
    (
        UnitKind::Rider,
        WorkKind::Attack,
        View::NE,
        include_bytes!("../../../assets/units/rider_attack_ne.png"),
    ),
    (
        UnitKind::Rider,
        WorkKind::Attack,
        View::N,
        include_bytes!("../../../assets/units/rider_attack_n.png"),
    ),
    (
        UnitKind::Scout,
        WorkKind::Attack,
        View::S,
        include_bytes!("../../../assets/units/scout_attack_s.png"),
    ),
    (
        UnitKind::Scout,
        WorkKind::Attack,
        View::SE,
        include_bytes!("../../../assets/units/scout_attack_se.png"),
    ),
    (
        UnitKind::Scout,
        WorkKind::Attack,
        View::E,
        include_bytes!("../../../assets/units/scout_attack_e.png"),
    ),
    (
        UnitKind::Scout,
        WorkKind::Attack,
        View::NE,
        include_bytes!("../../../assets/units/scout_attack_ne.png"),
    ),
    (
        UnitKind::Scout,
        WorkKind::Attack,
        View::N,
        include_bytes!("../../../assets/units/scout_attack_n.png"),
    ),
    (
        UnitKind::Rider,
        WorkKind::Idle,
        View::S,
        include_bytes!("../../../assets/units/rider_idle_s.png"),
    ),
    (
        UnitKind::Rider,
        WorkKind::Idle,
        View::SE,
        include_bytes!("../../../assets/units/rider_idle_se.png"),
    ),
    (
        UnitKind::Rider,
        WorkKind::Idle,
        View::E,
        include_bytes!("../../../assets/units/rider_idle_e.png"),
    ),
    (
        UnitKind::Rider,
        WorkKind::Idle,
        View::NE,
        include_bytes!("../../../assets/units/rider_idle_ne.png"),
    ),
    (
        UnitKind::Rider,
        WorkKind::Idle,
        View::N,
        include_bytes!("../../../assets/units/rider_idle_n.png"),
    ),
    (
        UnitKind::Rider,
        WorkKind::Death,
        View::E,
        include_bytes!("../../../assets/units/rider_death_e.png"),
    ),
    (
        UnitKind::Scout,
        WorkKind::Idle,
        View::S,
        include_bytes!("../../../assets/units/scout_idle_s.png"),
    ),
    (
        UnitKind::Scout,
        WorkKind::Idle,
        View::SE,
        include_bytes!("../../../assets/units/scout_idle_se.png"),
    ),
    (
        UnitKind::Scout,
        WorkKind::Idle,
        View::E,
        include_bytes!("../../../assets/units/scout_idle_e.png"),
    ),
    (
        UnitKind::Scout,
        WorkKind::Idle,
        View::NE,
        include_bytes!("../../../assets/units/scout_idle_ne.png"),
    ),
    (
        UnitKind::Scout,
        WorkKind::Idle,
        View::N,
        include_bytes!("../../../assets/units/scout_idle_n.png"),
    ),
    (
        UnitKind::Scout,
        WorkKind::Death,
        View::E,
        include_bytes!("../../../assets/units/scout_death_e.png"),
    ),
    (
        UnitKind::Ram,
        WorkKind::Attack,
        View::S,
        include_bytes!("../../../assets/units/ram_attack_s.png"),
    ),
    (
        UnitKind::Ram,
        WorkKind::Attack,
        View::SE,
        include_bytes!("../../../assets/units/ram_attack_se.png"),
    ),
    (
        UnitKind::Ram,
        WorkKind::Attack,
        View::E,
        include_bytes!("../../../assets/units/ram_attack_e.png"),
    ),
    (
        UnitKind::Ram,
        WorkKind::Attack,
        View::NE,
        include_bytes!("../../../assets/units/ram_attack_ne.png"),
    ),
    (
        UnitKind::Ram,
        WorkKind::Attack,
        View::N,
        include_bytes!("../../../assets/units/ram_attack_n.png"),
    ),
    (
        UnitKind::Ram,
        WorkKind::Death,
        View::E,
        include_bytes!("../../../assets/units/ram_death_e.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Chop,
        View::S,
        include_bytes!("../../../assets/units/worker_chop_s.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Chop,
        View::SE,
        include_bytes!("../../../assets/units/worker_chop_se.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Chop,
        View::E,
        include_bytes!("../../../assets/units/worker_chop_e.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Chop,
        View::NE,
        include_bytes!("../../../assets/units/worker_chop_ne.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Chop,
        View::N,
        include_bytes!("../../../assets/units/worker_chop_n.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Mine,
        View::S,
        include_bytes!("../../../assets/units/worker_mine_s.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Mine,
        View::SE,
        include_bytes!("../../../assets/units/worker_mine_se.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Mine,
        View::E,
        include_bytes!("../../../assets/units/worker_mine_e.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Mine,
        View::NE,
        include_bytes!("../../../assets/units/worker_mine_ne.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Mine,
        View::N,
        include_bytes!("../../../assets/units/worker_mine_n.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Forage,
        View::S,
        include_bytes!("../../../assets/units/worker_forage_s.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Forage,
        View::SE,
        include_bytes!("../../../assets/units/worker_forage_se.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Forage,
        View::E,
        include_bytes!("../../../assets/units/worker_forage_e.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Forage,
        View::NE,
        include_bytes!("../../../assets/units/worker_forage_ne.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Forage,
        View::N,
        include_bytes!("../../../assets/units/worker_forage_n.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Farm,
        View::S,
        include_bytes!("../../../assets/units/worker_farm_s.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Farm,
        View::SE,
        include_bytes!("../../../assets/units/worker_farm_se.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Farm,
        View::E,
        include_bytes!("../../../assets/units/worker_farm_e.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Farm,
        View::NE,
        include_bytes!("../../../assets/units/worker_farm_ne.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Farm,
        View::N,
        include_bytes!("../../../assets/units/worker_farm_n.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Build,
        View::S,
        include_bytes!("../../../assets/units/worker_build_s.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Build,
        View::SE,
        include_bytes!("../../../assets/units/worker_build_se.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Build,
        View::E,
        include_bytes!("../../../assets/units/worker_build_e.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Build,
        View::NE,
        include_bytes!("../../../assets/units/worker_build_ne.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Build,
        View::N,
        include_bytes!("../../../assets/units/worker_build_n.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Carry,
        View::S,
        include_bytes!("../../../assets/units/worker_carry_s.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Carry,
        View::SE,
        include_bytes!("../../../assets/units/worker_carry_se.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Carry,
        View::E,
        include_bytes!("../../../assets/units/worker_carry_e.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Carry,
        View::NE,
        include_bytes!("../../../assets/units/worker_carry_ne.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::Carry,
        View::N,
        include_bytes!("../../../assets/units/worker_carry_n.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryFood,
        View::S,
        include_bytes!("../../../assets/units/worker_carry_food_s.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryFood,
        View::SE,
        include_bytes!("../../../assets/units/worker_carry_food_se.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryFood,
        View::E,
        include_bytes!("../../../assets/units/worker_carry_food_e.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryFood,
        View::NE,
        include_bytes!("../../../assets/units/worker_carry_food_ne.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryFood,
        View::N,
        include_bytes!("../../../assets/units/worker_carry_food_n.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryGold,
        View::S,
        include_bytes!("../../../assets/units/worker_carry_gold_s.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryGold,
        View::SE,
        include_bytes!("../../../assets/units/worker_carry_gold_se.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryGold,
        View::E,
        include_bytes!("../../../assets/units/worker_carry_gold_e.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryGold,
        View::NE,
        include_bytes!("../../../assets/units/worker_carry_gold_ne.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryGold,
        View::N,
        include_bytes!("../../../assets/units/worker_carry_gold_n.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryStone,
        View::S,
        include_bytes!("../../../assets/units/worker_carry_stone_s.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryStone,
        View::SE,
        include_bytes!("../../../assets/units/worker_carry_stone_se.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryStone,
        View::E,
        include_bytes!("../../../assets/units/worker_carry_stone_e.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryStone,
        View::NE,
        include_bytes!("../../../assets/units/worker_carry_stone_ne.png"),
    ),
    (
        UnitKind::Worker,
        WorkKind::CarryStone,
        View::N,
        include_bytes!("../../../assets/units/worker_carry_stone_n.png"),
    ),
];

/// 3D renders of world objects (`tools/blender`, `[node.*]`): kind, depletion
/// stage (0 = full), variant, PNG. A kind with no entry here is painted.
pub const NODE_IMAGES: &[(NodeKind, usize, usize, &[u8])] = &[
    (
        NodeKind::Tree,
        0,
        0,
        include_bytes!("../../../assets/nodes/tree_full_0.png"),
    ),
    (
        NodeKind::Tree,
        0,
        1,
        include_bytes!("../../../assets/nodes/tree_full_1.png"),
    ),
    (
        NodeKind::Tree,
        0,
        2,
        include_bytes!("../../../assets/nodes/tree_full_2.png"),
    ),
    (
        NodeKind::Tree,
        0,
        3,
        include_bytes!("../../../assets/nodes/tree_full_3.png"),
    ),
    (
        NodeKind::Tree,
        0,
        4,
        include_bytes!("../../../assets/nodes/tree_full_4.png"),
    ),
    (
        NodeKind::Tree,
        0,
        5,
        include_bytes!("../../../assets/nodes/tree_full_5.png"),
    ),
    (
        NodeKind::Tree,
        1,
        0,
        include_bytes!("../../../assets/nodes/tree_stump_0.png"),
    ),
    (
        NodeKind::Berries,
        0,
        0,
        include_bytes!("../../../assets/nodes/berries_full_0.png"),
    ),
    (
        NodeKind::Berries,
        0,
        1,
        include_bytes!("../../../assets/nodes/berries_full_1.png"),
    ),
    (
        NodeKind::Berries,
        1,
        0,
        include_bytes!("../../../assets/nodes/berries_picked_0.png"),
    ),
    (
        NodeKind::Berries,
        1,
        1,
        include_bytes!("../../../assets/nodes/berries_picked_1.png"),
    ),
    (
        NodeKind::StoneMine,
        0,
        0,
        include_bytes!("../../../assets/nodes/stone_full_0.png"),
    ),
    (
        NodeKind::StoneMine,
        0,
        1,
        include_bytes!("../../../assets/nodes/stone_full_1.png"),
    ),
    (
        NodeKind::StoneMine,
        0,
        2,
        include_bytes!("../../../assets/nodes/stone_full_2.png"),
    ),
    (
        NodeKind::StoneMine,
        1,
        0,
        include_bytes!("../../../assets/nodes/stone_half_0.png"),
    ),
    (
        NodeKind::StoneMine,
        1,
        1,
        include_bytes!("../../../assets/nodes/stone_half_1.png"),
    ),
    (
        NodeKind::StoneMine,
        1,
        2,
        include_bytes!("../../../assets/nodes/stone_half_2.png"),
    ),
    (
        NodeKind::StoneMine,
        2,
        0,
        include_bytes!("../../../assets/nodes/stone_low_0.png"),
    ),
    (
        NodeKind::StoneMine,
        2,
        1,
        include_bytes!("../../../assets/nodes/stone_low_1.png"),
    ),
    (
        NodeKind::StoneMine,
        2,
        2,
        include_bytes!("../../../assets/nodes/stone_low_2.png"),
    ),
    (
        NodeKind::GoldMine,
        0,
        0,
        include_bytes!("../../../assets/nodes/gold_full_0.png"),
    ),
    (
        NodeKind::GoldMine,
        0,
        1,
        include_bytes!("../../../assets/nodes/gold_full_1.png"),
    ),
    (
        NodeKind::GoldMine,
        0,
        2,
        include_bytes!("../../../assets/nodes/gold_full_2.png"),
    ),
    (
        NodeKind::GoldMine,
        1,
        0,
        include_bytes!("../../../assets/nodes/gold_half_0.png"),
    ),
    (
        NodeKind::GoldMine,
        1,
        1,
        include_bytes!("../../../assets/nodes/gold_half_1.png"),
    ),
    (
        NodeKind::GoldMine,
        1,
        2,
        include_bytes!("../../../assets/nodes/gold_half_2.png"),
    ),
    (
        NodeKind::GoldMine,
        2,
        0,
        include_bytes!("../../../assets/nodes/gold_low_0.png"),
    ),
    (
        NodeKind::GoldMine,
        2,
        1,
        include_bytes!("../../../assets/nodes/gold_low_1.png"),
    ),
    (
        NodeKind::GoldMine,
        2,
        2,
        include_bytes!("../../../assets/nodes/gold_low_2.png"),
    ),
];

/// Where the base of a world object sits in its image, in tiles from the
/// top-left (the same numbers as in `manifest.toml`'s `[node.*] anchor`).
pub fn node_anchor(kind: NodeKind) -> (f32, f32) {
    match kind {
        NodeKind::Tree => (0.7, 1.45),
        NodeKind::Berries => (0.5, 0.6),
        NodeKind::GoldMine | NodeKind::StoneMine => (0.6, 0.7),
    }
}

/// A decoded world-object image at atlas resolution, with its size in tiles.
pub struct NodeImage {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
    pub wt: f32,
    pub ht: f32,
}

/// Decodes a node image (no team colour: world objects are neutral).
pub fn node_image(png: &[u8]) -> NodeImage {
    let (w, h, px) = decode(png, 0);
    assert!(w % 2 == 0 && h % 2 == 0, "bad node image size {w}x{h}");
    NodeImage {
        w: w / 2,
        h: h / 2,
        px: halve(&px, w, 0, w, h),
        wt: w as f32 / SHEET_PPU,
        ht: h as f32 / SHEET_PPU,
    }
}

/// Row of the planted foot in a cell of `cell` px (148 of 160; 0.8 of a big cell).
pub fn foot_y(cell: usize) -> f32 {
    // Big cells (rider, ram) plant higher: their near hooves and wheels reach
    // far below the centre point (`scene.py::setup_render` has the same rule).
    cell as f32 * if cell > CELL { 0.8 } else { 37.0 / 40.0 }
}

/// A decoded building image: RGBA8 at the atlas resolution plus its size in
/// pixels and its overhang (tiles above the footprint) for a `size`-tile building.
pub struct BuildingImage {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
    pub overhang: f32,
}

/// Decodes a building image made by `import_sheet --building SIZE`,
/// recoloured for one player. The image is `size * SHEET_PPU` px wide and
/// taller than that by the overhang.
pub fn building(png: &[u8], player: u8, size: i32) -> BuildingImage {
    let (w, h, px) = decode(png, player);
    assert_eq!(
        w as f32,
        size as f32 * SHEET_PPU,
        "building image must be {size} tiles wide"
    );
    assert!(h % 2 == 0 && h >= w, "bad building image height {h}");
    BuildingImage {
        w: w / 2,
        h: h / 2,
        px: halve(&px, w, 0, w, h),
        overhang: h as f32 / SHEET_PPU - size as f32,
    }
}

fn rgb_to_hsv(c: C) -> (f32, f32, f32) {
    let max = c[0].max(c[1]).max(c[2]);
    let min = c[0].min(c[1]).min(c[2]);
    let d = max - min;
    let h = if d <= 0.0 {
        0.0
    } else if max == c[0] {
        60.0 * ((c[1] - c[2]) / d).rem_euclid(6.0)
    } else if max == c[1] {
        60.0 * ((c[2] - c[0]) / d + 2.0)
    } else {
        60.0 * ((c[0] - c[1]) / d + 4.0)
    };
    (h, if max > 0.0 { d / max } else { 0.0 }, max)
}

fn hsv_to_rgb(h: f32, s: f32, v: f32, a: f32) -> C {
    let c = v * s;
    let hp = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [r + m, g + m, b + m, a]
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Swaps the sheet's team blue (hue ~200-245°, clearly saturated) for the
/// player's colour, keeping shading. Grey steel and outlines stay untouched.
pub fn recolor(c: C, team: C) -> C {
    if c[3] <= 0.0 {
        return c;
    }
    let (h, s, v) = rgb_to_hsv(c);
    let hue_w = 1.0 - smoothstep(22.0, 40.0, (h - 222.0).abs());
    let w = hue_w * smoothstep(0.22, 0.38, s) * smoothstep(0.08, 0.18, v);
    if w <= 0.0 {
        return c;
    }
    let (th, ts, tv) = rgb_to_hsv(team);
    // Reference brightness/saturation of the sheet's team blue.
    let (ref_s, ref_v) = (0.72, 0.85);
    let new = hsv_to_rgb(
        th,
        (s * ts / ref_s).clamp(0.0, 1.0),
        (v * tv / ref_v).clamp(0.0, 1.0),
        c[3],
    );
    [
        c[0] + (new[0] - c[0]) * w,
        c[1] + (new[1] - c[1]) * w,
        c[2] + (new[2] - c[2]) * w,
        c[3],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn west_views_mirror_east_ones() {
        assert_eq!(View::from_dir8(6), (View::E, true));
        assert_eq!(View::from_dir8(2), (View::E, false));
        assert_eq!(View::from_dir8(4), (View::N, false));
        assert_eq!(View::from_dir8(8), (View::S, false));
    }

    #[test]
    fn recolor_touches_blue_only() {
        let red = player_rgb(1);
        let steel = [0.62, 0.64, 0.68, 1.0];
        assert_eq!(recolor(steel, red), steel);
        let skin = [0.89, 0.70, 0.55, 1.0];
        assert_eq!(recolor(skin, red), skin);
        let blue = [0.24, 0.45, 0.85, 1.0];
        let out = recolor(blue, red);
        assert!(out[0] > out[2], "blue should turn red: {out:?}");
    }

    #[test]
    fn building_sheets_decode() {
        for &(kind, png) in BUILDING_SHEETS {
            let b = building(png, 1, kind.stats().size);
            assert!(b.px.chunks(4).any(|p| p[3] > 200));
            assert_eq!(b.px.len(), b.w * b.h * 4);
        }
    }

    #[test]
    fn sheets_decode() {
        for &(_, _, png) in SHEETS {
            let (cell, f) = frames(png, 1);
            assert!(cell >= CELL && cell % 8 == 0);
            assert_eq!(f.len(), 4);
            assert!(f[0].len() == cell * cell);
            assert!(f[0].chunks(4).any(|p| p[3] > 200));
        }
    }
}
