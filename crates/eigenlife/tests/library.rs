//! What other projects can rely on, seen from outside.

use eigenlife::{Config, Soup, World};

/// The four public fields are all there is to a soup, so whoever saves them can carry on.
#[test]
fn a_saved_soup_carries_on() {
    for world in [
        World::Mixed { programs: 512 },
        World::Grid {
            width: 32,
            height: 16,
        },
    ] {
        let mut soup = Soup::new(Config {
            world,
            ..Config::default()
        });
        (0..5).for_each(|_| soup.step());
        let mut later = Soup {
            config: soup.config.clone(),
            epoch: soup.epoch,
            ops: soup.ops,
            programs: soup.programs.clone(),
        };
        (0..5).for_each(|_| soup.step());
        (0..5).for_each(|_| later.step());
        assert!(soup.programs == later.programs && soup.ops == later.ops);
    }
}
