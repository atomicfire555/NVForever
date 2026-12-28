//! How hard a round and a blast hit: the mod's own tables, read from the player's install
//! (`NVSE\Plugins\NVDestruction\*.tsv`), and an estimate from the game's own figures for
//! what they do not list (other mods' weapons, or no tables at all).
//!
//! The tables are tab separated with a heading line [documented: their headings and the
//! comments over them, version 2.1.0]: a record by its plugin and local FormID, a
//! cartridge's muzzle energy in joules and width in millimetres, a class from 0 (soft lead)
//! to 6 (Gauss), a blast's charge in kg of TNT. None of their rows is in this code.

use std::collections::HashMap;

/// One round, or one pellet of a shot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Round {
    pub energy_j: f32,
    pub width_mm: f32,
    /// 0 to 6: how well it goes through things.
    pub class: u8,
    /// It burns its way in (lasers, plasma).
    pub heat: bool,
}

/// A record: its plugin's file name in lower case and its local FormID.
pub type Id = (String, u32);

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tables {
    pub ammo: HashMap<Id, Round>,
    pub guns: HashMap<Id, Round>,
    /// The charge, kg of TNT.
    pub blasts: HashMap<Id, f32>,
}

/// The rows of a table: each cell by its heading.
fn rows(text: &str) -> Vec<HashMap<&str, &str>> {
    let mut lines = text.lines().map(|l| l.trim_end_matches('\r').trim_start_matches('\u{feff}')).filter(|l| !l.starts_with('#') && !l.trim().is_empty());
    let Some(head) = lines.next() else { return Vec::new() };
    let head: Vec<&str> = head.split('\t').map(str::trim).collect();
    lines.map(|l| head.iter().copied().zip(l.split('\t').map(str::trim)).collect()).collect()
}

fn id(row: &HashMap<&str, &str>) -> Option<Id> {
    let local = u32::from_str_radix(row.get("local_id")?, 16).ok()? & 0x00FF_FFFF;
    Some((row.get("file")?.to_ascii_lowercase(), local))
}

fn rounds(text: &str) -> HashMap<Id, Round> {
    let num = |r: &HashMap<&str, &str>, k: &str| r.get(k).and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite() && *v >= 0.0);
    rows(text)
        .iter()
        .filter_map(|r| {
            let round = Round { energy_j: num(r, "energy_j")?, width_mm: num(r, "width_mm").unwrap_or(8.0).min(60.0), class: num(r, "class")?.min(6.0) as u8, heat: num(r, "heat").unwrap_or(0.0) > 0.0 };
            Some((id(r)?, round))
        })
        .collect()
}

impl Tables {
    /// From the texts of `ammo.tsv`, `guns.tsv` and `explosions.tsv`, those there are.
    pub fn read(ammo: Option<&str>, guns: Option<&str>, explosions: Option<&str>) -> Tables {
        let blasts = explosions
            .map(|t| rows(t).iter().filter_map(|r| Some((id(r)?, r.get("charge_kg")?.parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 0.0)?))).collect())
            .unwrap_or_default();
        Tables { ammo: ammo.map(rounds).unwrap_or_default(), guns: guns.map(rounds).unwrap_or_default(), blasts }
    }

    pub fn len(&self) -> usize {
        self.ammo.len() + self.guns.len() + self.blasts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// A round of a weapon no table lists, from the damage one projectile of it does [design:
/// "Guns from other mods … now hit cover by their own strength", the mod's changelog; the
/// curve is our own, a power of the damage through a 9 mm pistol's and an anti-materiel
/// rifle's usual figures (16 damage, some 550 J; 110 damage, some 16,600 J)].
pub fn round_of_damage(damage: f32, pellets: u32, burns: bool) -> Round {
    let d = damage.clamp(1.0, 400.0);
    let energy_j = (4.05 * d.powf(1.77)).clamp(60.0, 45_000.0);
    let class = match energy_j {
        _ if pellets > 1 => 0,
        e if e < 400.0 => 0,
        e if e < 950.0 => 1,
        e if e < 1600.0 => 2,
        e if e < 3000.0 => 3,
        e if e < 8000.0 => 4,
        e if e < 30_000.0 => 5,
        _ => 6,
    };
    let width_mm = (energy_j / 550.0).powf(0.12) * if class >= 3 { 6.0 } else { 9.0 };
    Round { energy_j, width_mm, class, heat: burns }
}

/// The charge of an explosion no table lists, from its damage and radius (game units)
/// [design: scaled so that 100 damage over 450 units, a frag grenade's sort, is 0.25 kg].
pub fn charge_of(damage: f32, radius: f32) -> f32 {
    if damage <= 0.0 || radius <= 0.0 {
        return 0.0;
    }
    (0.25 * (damage / 100.0) * (radius / 450.0)).clamp(0.0, 200.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_are_read_by_their_headings() {
        let t = Tables::read(
            Some("# made up\nammo\tfile\tlocal_id\tcartridge\tclass\tenergy_j\twidth_mm\tpellets\theat\texplosive_kg\nA\tFoo.ESM\t00aB12\tx\t3\t1000\t5.5\t1\t0\t0\nB\tFoo.esm\tzz\tx\t3\t1000\t5.5\t1\t0\t0\n"),
            Some("weapon\tfile\tlocal_id\tkind\tclass\tenergy_j\twidth_mm\theat\r\nC\tBar.esp\t000001\tlaser\t9\t1500\t6\t1\r\n"),
            Some("explosion\tfile\tlocal_id\tcharge_kg\nD\tfoo.esm\t000002\t0.5\nE\tfoo.esm\t000003\tmuch\n"),
        );
        assert_eq!(t.ammo, HashMap::from([(("foo.esm".into(), 0xAB12), Round { energy_j: 1000.0, width_mm: 5.5, class: 3, heat: false })]));
        assert_eq!(t.guns[&("bar.esp".into(), 1)], Round { energy_j: 1500.0, width_mm: 6.0, class: 6, heat: true });
        assert_eq!(t.blasts, HashMap::from([(("foo.esm".into(), 2), 0.5)]));
        assert!(Tables::read(None, None, Some("")).is_empty());
    }

    #[test]
    fn a_stronger_gun_is_a_stronger_round() {
        let e = |d| round_of_damage(d, 1, false);
        assert_eq!([16.0, 26.0, 45.0, 110.0].map(|d| e(d).class), [1, 2, 4, 5]);
        assert!((e(16.0).energy_j - 550.0).abs() < 40.0 && (e(110.0).energy_j - 16_600.0).abs() < 900.0);
        assert_eq!(round_of_damage(60.0, 7, false).class, 0);
        assert!((charge_of(100.0, 450.0) - 0.25).abs() < 1e-6 && charge_of(0.0, 100.0) == 0.0);
    }
}
