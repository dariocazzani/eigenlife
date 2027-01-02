//! Our soups must match the original's byte for byte.
//!
//! The numbers come from the original C++ code (cubff, commit f212e84), which
//! `scripts/reference.sh` runs. A fingerprint is the FNV-1a hash of a soup of 2,048
//! programs after 65 epochs.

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
    soup.programs[0][..planted.len()].copy_from_slice(planted);
    (0..65).for_each(|_| soup.step());
    soup
}

#[test]
fn every_language() {
    // The fingerprint and how many instructions ran, mixed and on a grid.
    #[rustfmt::skip]
    let expected = [
        ("bff_noheads_4bit", (0xd167_a050_ab75_b463, 86_803_263), (0xfa11_da0f_50a2_1c61, 63_141_240)),
        ("bff_noheads", (0x5877_f5e0_6635_f5ad, 4_457_795), (0x84fd_8f17_5be2_8a7f, 2_975_394)),
        ("bff_perm", (0x9c3c_77d0_82c0_4739, 5_985_647), (0x4136_2102_1a7a_aba6, 5_524_840)),
        ("bff_selfmove", (0x4b75_04f4_ea72_073f, 5_798_607), (0xd645_6943_86a5_2162, 4_020_214)),
        ("bff", (0xf11c_96db_2dc2_58eb, 4_971_443), (0x1505_3799_6bda_a88c, 3_823_938)),
        ("bff8_noheads", (0xe3a9_1e82_7ca9_b612, 26_879_821), (0x7b9c_633c_646a_3dd9, 20_348_919)),
        ("bff8", (0x17a8_869d_83fe_d310, 27_812_597), (0x7ba3_13c3_3f2c_fb6d, 20_082_455)),
        ("forth", (0xe58e_181c_49cd_7326, 19_213_106), (0x9782_b9cb_a183_0d02, 14_160_286)),
        ("forthcopy", (0x18a5_f080_6718_6959, 18_523_999), (0x96b8_5583_3625_2ee6, 13_359_634)),
        ("forthtrivial_reset", (0x6e11_50cf_6e57_76ed, 24_042_728), (0x87e1_9e25_0bb3_b3fb, 16_271_567)),
        ("forthtrivial", (0xd06b_865a_b485_46ff, 24_978_858), (0x4595_b3d6_2f04_0a7d, 16_430_723)),
        ("rsubleq4", (0x87b4_f85e_f283_a45e, 16_015_719), (0x3423_94bc_a5ba_ee4e, 10_306_645)),
        ("subleq", (0x0bac_c968_0ada_e5be, 402_937), (0x706d_53c6_3a3d_e51e, 325_779)),
    ];
    assert_eq!(expected.len(), Language::names().count());
    let mut wrong = Vec::new();
    for (name, mixed, grid) in expected {
        for (world, original) in [(MIXED, mixed), (GRID, grid)] {
            let soup = grow(name, world, 10248, &[]);
            if (soup.fingerprint(), soup.ops) != original {
                wrong.push((name, world));
            }
        }
    }
    assert!(wrong.is_empty(), "no longer match the original: {wrong:?}");
}

/// Soups full of replicators, and how many the original counts in them.
#[test]
fn living_soups() {
    let count = |soup: &Soup| {
        let found = soup.replicators(|tape| soup.config.language.run(tape, 8192));
        found.len()
    };
    let replicator = b"[{.>]++++++++++++++++++++++++++++++++++++++++++++++++++++++]>.{[";
    let planted = grow("bff_noheads", MIXED, 22, replicator);
    assert_eq!(planted.fingerprint(), 0xbc90_c48f_0586_3025);
    assert_eq!(planted.ops, 51_088_960);
    assert_eq!(count(&planted), 748);

    // Here the count depends on the random partners that programs are tested with.
    let mut dense = grow("bff_noheads_4bit", MIXED, 10248, &[]);
    (65..129).for_each(|_| dense.step());
    assert_eq!(count(&dense), 1044);
}

/// The hand-written replicators do copy themselves, in every language.
#[test]
fn replicators() {
    for name in Language::names() {
        let language = Language::named(name).unwrap();
        for key in 0..20 {
            let program = language.replicator(key).unwrap();
            let score = selfrep::score(&program, key, |tape| language.run(tape, 8192));
            assert!(
                score >= selfrep::REPLICATES,
                "{name}, key {key}: score {score}"
            );
        }
    }
}
