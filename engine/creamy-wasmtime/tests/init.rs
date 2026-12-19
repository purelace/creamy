mod general;

use std::{num::NonZeroU8, time::Duration};

use self::general::{TestContext, init_engine};

const ROUNDTRIP: NonZeroU8 = NonZeroU8::new(2).unwrap();

#[test]
fn preload_plugin() -> anyhow::Result<()> {
    let context = TestContext::new()?;
    context.copy_to_plugin_dir("ping.cmy")?;

    let mut engine = init_engine(context.tempdir.path().to_string_lossy())?;

    loop {
        engine.tick(ROUNDTRIP)?;
        if engine.loaded_plugins() == 2 {
            break;
        }
        std::thread::sleep(Duration::from_millis(16));
    }

    Ok(())
}

#[test]
fn load_plugin() -> anyhow::Result<()> {
    let context = TestContext::new()?;

    let mut engine = init_engine(context.tempdir.path().to_string_lossy())?;
    let mut loaded = false;

    loop {
        engine.tick(ROUNDTRIP)?;
        if engine.loaded_plugins() == 2 {
            break;
        }
        if !loaded {
            loaded = true;
            context.copy_to_plugin_dir("ping.cmy")?;
        }

        std::thread::sleep(Duration::from_millis(16));
    }

    Ok(())
}
