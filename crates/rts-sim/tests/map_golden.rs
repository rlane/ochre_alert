//! Golden hashes of the classic procedural maps.
//!
//! Server, browser, replays, and Elo history all rely on these maps staying
//! byte-identical. If a hash changes, treat it as a bug unless the change is deliberate;
//! regenerate with `MAP_GOLDEN_PRINT=1 cargo test -p rts-sim --test map_golden -- --nocapture`.
//!
//! Some river and road curves go through the platform's `sin`/`cos`, so the hashes are pinned for x86-64
//! Linux only.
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
    (42, 192, 2, 0x1c6317f5bc9da6b7),
    (1337, 192, 2, 0xf47aa3fde7a22f66),
    (42, 192, 3, 0x4526139bd018af57),
    (1337, 192, 3, 0x400c0cb858611d6c),
    (42, 192, 4, 0xbcb521109baed29a),
    (1337, 192, 4, 0xb559e42f95a23100),
    (42, 256, 2, 0x2069118439668544),
    (1337, 256, 2, 0xe03b0cf5a222c6a9),
    (42, 256, 3, 0x02839fa40583e2fa),
    (1337, 256, 3, 0xe3a53e867c75c886),
    (42, 256, 4, 0x927a2a8a7190ec05),
    (1337, 256, 4, 0xf72bc2fdc34c39fb),
    (42, 320, 2, 0xb9e75543bc408280),
    (1337, 320, 2, 0xc5f83afa604988a7),
    (42, 320, 3, 0xb471f886668a5259),
    (1337, 320, 3, 0x31e8a117f7e08975),
    (42, 320, 4, 0x8c375e47bbdcc5bd),
    (1337, 320, 4, 0x2e3aec539ecbe782),
    (42, 384, 2, 0xabf1174ec6623e09),
    (1337, 384, 2, 0x7eea9e5c68cf269e),
    (42, 384, 3, 0x9d3a2819a0548410),
    (1337, 384, 3, 0x2a12ec33d073fab1),
    (42, 384, 4, 0xd888945ab05ee13e),
    (1337, 384, 4, 0x4a158336e32514db),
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
