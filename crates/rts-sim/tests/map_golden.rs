//! Golden hashes of the classic procedural maps.
//!
//! Server, browser, replays, and Elo history all rely on these maps staying
//! byte-identical. If a hash changes, treat it as a bug unless the change is deliberate;
//! regenerate with `MAP_GOLDEN_PRINT=1 cargo test -p rts-sim --test map_golden -- --nocapture`.
//!
//! Heights go through the platform's `sin`/`cos`, so the hashes are pinned for x86-64 Linux only.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use rts_sim::terrain::generate_procedural_map_with_features;
use rts_sim::types::MapBiome;

/// FNV-1a: `DefaultHasher` is not guaranteed stable between Rust releases.
struct Fnv(u64);

impl Fnv {
    fn bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    fn f32(&mut self, v: f32) {
        self.bytes(&v.to_bits().to_le_bytes());
    }
}

fn map_hash(seed: u64, size: u32, teams: u8) -> u64 {
    let (grid, meta, features) =
        generate_procedural_map_with_features(seed, size, size, teams, MapBiome::TemperateTown);
    let mut h = Fnv(0xcbf2_9ce4_8422_2325);
    h.bytes(&grid.cells);
    grid.heights.iter().for_each(|&v| h.f32(v));
    grid.river_sdf.iter().for_each(|&v| h.f32(v));
    h.bytes(serde_json::to_string(&meta).unwrap().as_bytes());
    h.bytes(features.to_json().unwrap().as_bytes());
    h.0
}

const GOLDEN: &[(u64, u32, u8, u64)] = &[
    (42, 192, 2, 0xb31087a62115ccb0),
    (1337, 192, 2, 0x2ed1986022ef6900),
    (42, 192, 3, 0xe90955882570aa4c),
    (1337, 192, 3, 0x01bafaee0f3d1db1),
    (42, 192, 4, 0x716adff0fd4b024e),
    (1337, 192, 4, 0x4300595a170b7552),
    (42, 256, 2, 0xb2d83ac5ed82ce83),
    (1337, 256, 2, 0xbb41536003d6714d),
    (42, 256, 3, 0xc8185d5824f4fc81),
    (1337, 256, 3, 0xc7e8f223c7f1d9b5),
    (42, 256, 4, 0x898cef26ef824e98),
    (1337, 256, 4, 0x3a4e10dea5fc8d2e),
    (42, 320, 2, 0x9c85b68cda3d971b),
    (1337, 320, 2, 0x227650762def8c4b),
    (42, 320, 3, 0x46ed5ba179298a11),
    (1337, 320, 3, 0x082382fa08b2cb74),
    (42, 320, 4, 0x3b3b7a30a5604314),
    (1337, 320, 4, 0xb1a06d1a375c182f),
    (42, 384, 2, 0x6d2c9b8236f2da57),
    (1337, 384, 2, 0xd6ff19f2cc13eb68),
    (42, 384, 3, 0x62513b5995da8a57),
    (1337, 384, 3, 0xabcf33db0475c87b),
    (42, 384, 4, 0x334cd7436f09a7ee),
    (1337, 384, 4, 0x9f8fed98a6e6cb31),
];

#[test]
fn classic_maps_are_byte_identical() {
    let print = std::env::var_os("MAP_GOLDEN_PRINT").is_some();
    let mut changed = Vec::new();
    let mut golden = GOLDEN.iter();
    for size in [192, 256, 320, 384] {
        for teams in [2, 3, 4] {
            for seed in [42, 1337] {
                let hash = map_hash(seed, size, teams);
                if print {
                    println!("    ({seed}, {size}, {teams}, 0x{hash:016x}),");
                } else if golden.next() != Some(&(seed, size, teams, hash)) {
                    changed.push((seed, size, teams));
                }
            }
        }
    }
    assert!(
        changed.is_empty(),
        "classic maps changed (seed, size, teams): {changed:?}"
    );
}
