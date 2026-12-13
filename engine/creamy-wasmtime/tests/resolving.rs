//TODO: move this tests to engine tests
mod general;

use std::num::NonZeroU8;

use creamy::Unused;
use creamy_wasmtime::Wasm;

use self::general::{PluginEngine, TestContext, fixtures_path, init_engine};

const ROUNDTRIP: NonZeroU8 = NonZeroU8::new(4).unwrap();

fn read_plugin(plugin: &str) -> anyhow::Result<Box<[u8]>> {
    let path = fixtures_path().join(plugin);
    let plugin = std::fs::read(path)?.into_boxed_slice();
    Ok(plugin)
}

fn load_and_wait(engine: &mut PluginEngine<Wasm, Unused>, plugin: &str) -> anyhow::Result<()> {
    engine
        .runtime_mut()
        .loader_mut()
        .load_manually(read_plugin(plugin)?);
    engine.tick(ROUNDTRIP);
    println!("Loaded plugins: {}", engine.loaded_plugins());
    Ok(())
}

#[test]
#[should_panic(expected = "Protocol 'empty' is already provided by 'empty'")]
fn try_provide_already_provided_protocol() {
    protocol_provided_runner().unwrap();
}

fn protocol_provided_runner() -> anyhow::Result<()> {
    let context = TestContext::new()?;
    let mut engine = init_engine(context.tempdir.path().to_string_lossy())?;
    load_and_wait(&mut engine, "empty.cmy")?;
    load_and_wait(&mut engine, "empty.cmy")?;

    if let Some(e) = engine.errors().drain(..).next() {
        panic!("{e}");
    }

    panic!("no error occurred")
}

#[test]
#[should_panic(expected = "Protocol 'empty' is busy")]
fn try_consume_busy_protocol() {
    protocol_busy_runner().unwrap();
}

fn protocol_busy_runner() -> anyhow::Result<()> {
    let context = TestContext::new()?;
    let mut engine = init_engine(context.tempdir.path().to_string_lossy())?;
    load_and_wait(&mut engine, "empty.cmy")?;
    load_and_wait(&mut engine, "empty_consumer.cmy")?;
    load_and_wait(&mut engine, "empty_consumer.cmy")?;

    if let Some(e) = engine.errors().drain(..).next() {
        panic!("{e}");
    }

    panic!("no error occurred")
}
