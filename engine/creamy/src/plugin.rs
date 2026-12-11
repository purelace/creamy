use creamy_engine_core::{Runtime, bus::core::Subscriber, manifest::Package};
use creamy_sdk::{api::Plugin, state::PluginState};

use crate::system::System;

pub enum PluginType<R, P, const MM: usize, const MS: usize>
where
    R: Runtime<MM>,
    P: Plugin,
{
    System(PluginState<System<MS>>),
    Custom(PluginState<P>),
    Module(R::Module),
}

impl<R, P, const MM: usize, const MS: usize> PluginType<R, P, MM, MS>
where
    R: Runtime<MM>,
    P: Plugin,
{
    pub fn as_custom(&self) -> &P {
        match self {
            PluginType::Custom(c) => c,
            PluginType::System(_) => {
                panic!("invalid subscriber type: System, expected: Custom")
            }
            PluginType::Module(_) => {
                panic!("invalid subscriber type: Module, expected: Custom")
            }
        }
    }

    pub fn as_custom_mut(&mut self) -> &mut P {
        match self {
            PluginType::Custom(c) => c,
            PluginType::System(_) => {
                panic!("invalid subscriber type: System, expected: Custom")
            }
            PluginType::Module(_) => {
                panic!("invalid subscriber type: Module, expected: Custom")
            }
        }
    }
}

pub struct PluginData<R, P, const MM: usize, const MS: usize>
where
    R: Runtime<MM>,
    P: Plugin,
{
    pub(crate) manifest: Option<Package>,
    pub(crate) kind: PluginType<R, P, MM, MS>,
}

impl<R, P, const MM: usize, const MS: usize> PluginData<R, P, MM, MS>
where
    R: Runtime<MM>,
    P: Plugin,
{
    pub const fn manifest(&self) -> Option<&Package> {
        self.manifest.as_ref()
    }

    pub const fn inner(&self) -> &PluginType<R, P, MM, MS> {
        &self.kind
    }

    pub const fn inner_mut(&mut self) -> &mut PluginType<R, P, MM, MS> {
        &mut self.kind
    }
}

impl<R, P, const MM: usize, const MS: usize> Subscriber for PluginData<R, P, MM, MS>
where
    R: Runtime<MM>,
    P: Plugin,
{
    fn notify(&mut self) {
        match &mut self.kind {
            PluginType::System(s) => s.notify(),
            PluginType::Custom(s) => s.notify(),
            PluginType::Module(s) => s.notify(),
        }
    }
}
