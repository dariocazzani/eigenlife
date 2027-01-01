//! Our soups must match the original's byte for byte.
//!
//! The fingerprints come from the original C++ code (cubff, commit f212e84), which
//! `scripts/reference.sh` runs. Each is the FNV-1a hash of a soup of 2,048 programs
//! after 65 epochs.

use eigenlife::{selfrep, Config, Language, Soup, World};

const MIXED: World = World::Mixed { programs: 2048 };
const GRID: World = World::Grid {
    width: 64,
    height: 32,
};

fn grow(language: &str, world: World, seed: u64, planted: &[u8]) -> Soup {
    let language = Language::named(language).unwrap();
    let mut soup = Soup::new(Config {
        language,
        world,
        seed,
        ..Config::default()
    });
    soup.bytes[..planted.len()].copy_from_slice(planted);
    (0..65).for_each(|_| soup.step());
    soup
}

#[test]
fn every_language() {
    // Mixed, and on a grid.
    let expected = [
        (
            "bff_noheads_4bit",
            0xd167_a050_ab75_b463,
            0xfa11_da0f_50a2_1c61,
        ),
        ("bff_noheads", 0x5877_f5e0_6635_f5ad, 0x84fd_8f17_5be2_8a7f),
        ("bff_perm", 0x9c3c_77d0_82c0_4739, 0x4136_2102_1a7a_aba6),
        ("bff_selfmove", 0x4b75_04f4_ea72_073f, 0xd645_6943_86a5_2162),
        ("bff", 0xf11c_96db_2dc2_58eb, 0x1505_3799_6bda_a88c),
        ("bff8_noheads", 0xe3a9_1e82_7ca9_b612, 0x7b9c_633c_646a_3dd9),
        ("bff8", 0x17a8_869d_83fe_d310, 0x7ba3_13c3_3f2c_fb6d),
        ("forth", 0xe58e_181c_49cd_7326, 0x9782_b9cb_a183_0d02),
        ("forthcopy", 0x18a5_f080_6718_6959, 0x96b8_5583_3625_2ee6),
        (
            "forthtrivial_reset",
            0x6e11_50cf_6e57_76ed,
            0x87e1_9e25_0bb3_b3fb,
        ),
        ("forthtrivial", 0xd06b_865a_b485_46ff, 0x4595_b3d6_2f04_0a7d),
        ("rsubleq4", 0x87b4_f85e_f283_a45e, 0x3423_94bc_a5ba_ee4e),
        ("subleq", 0x0bac_c968_0ada_e5be, 0x706d_53c6_3a3d_e51e),
    ];
    assert_eq!(expected.len(), Language::names().count());
    let mut wrong = Vec::new();
    for (name, mixed, grid) in expected {
        for (world, hash) in [(MIXED, mixed), (GRID, grid)] {
            if grow(name, world, 10248, &[]).fingerprint() != hash {
                wrong.push((name, world));
            }
        }
    }
    assert!(wrong.is_empty(), "no longer match the original: {wrong:?}");
}

/// A soup full of replicators, and how many the original counts in it.
#[test]
fn living_soup() {
    let replicator = b"[{.>]++++++++++++++++++++++++++++++++++++++++++++++++++++++]>.{[";
    let soup = grow("bff_noheads", MIXED, 22, replicator);
    assert_eq!(soup.fingerprint(), 0xbc90_c48f_0586_3025);
    assert_eq!(soup.replicators().len(), 748);
}

/// The hand-written replicators do copy themselves, in every language.
#[test]
fn replicators() {
    for name in Language::names() {
        let language = Language::named(name).unwrap();
        for key in 0..20 {
            let program = language.replicator(key).unwrap();
            let score = selfrep::score(&language, &program, key, 8192);
            assert!(
                score >= selfrep::REPLICATES,
                "{name}, key {key}: score {score}"
            );
        }
    }
}
