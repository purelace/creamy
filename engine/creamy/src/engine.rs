#![allow(clippy::needless_pass_by_value)]

use alloc::{boxed::Box, string::String, vec::Vec};
use core::num::{NonZeroU8, NonZeroU32};

use creamy_engine_core::{
    InEvent, Module, ModuleEvent, ModuleToken, PollStatus, Runtime,
    bus::{
        AllocatedId, FrameBus,
        core::{
            SubscriberId,
            buffer::{IncBuf, OutBuf},
        },
        key::{Key, Unnamed},
        permissions::{
            ConsumeRequest, PermissionToken, ProtocolDirection, ProtocolToken, ProvidedProtocol,
        },
    },
    manifest::{Package, Version},
    scanner::ApiScanner,
};
use creamy_sdk::{ProtocolId, api::Plugin, state::PluginState};
use hashbrown::HashMap;
use rustc_hash::FxBuildHasher;

use crate::{
    GlobalProtocolId,
    error::{Error, ResolutionError},
    plugin::{PluginData, PluginType},
    registry::{AccessPolicy, ProtocolContext, ProtocolRegistry, State},
    scanner::{Api, CheckedProtocolApi, PluginApi},
    system::System,
};

pub struct PluginKey(Key<Unnamed>);

impl PluginKey {
    #[must_use]
    pub const fn id(&self) -> SubscriberId {
        self.0.id()
    }
}

const SYSTEM_PLUGIN: SubscriberId = SubscriberId::new(NonZeroU8::new(1).unwrap());
pub const SYSTEM_PROTOCOL: ProtocolId = ProtocolId::new_u8(1).unwrap();
//const SYSTEM_OWNER: Owner = Owner::new(SYSTEM_PLUGIN, SYSTEM_PROTOCOL);

/*
 * Load a package
 * Init a plugin
 * Add to the bus
 * Resolve dependencies
 * Send system frames
 * Finish the plugin initialization
 */

/*
 * Unload a plugin
 * Remove from the bus
 * Send system frames
 */

enum ModuleType<R, P>
where
    R: Runtime,
    P: Plugin,
{
    Module { module: R::Module },
    Plugin { data: P::CustomData },
}

struct ValidationContext<R, P>
where
    R: Runtime,
    P: Plugin,
{
    module: ModuleType<R, P>,
    id: AllocatedId,
    package: Package,
    list: Vec<PluginApi>,
}

enum Protocol {
    Consumed {
        id: GlobalProtocolId,
        token: Option<PermissionToken>,
    },
    Provided {
        id: GlobalProtocolId,
    },
}

#[derive(Default)]
struct PluginProtocolList {
    protocols: Vec<Protocol>,
}

enum Command {
    ProtocolDeclared {
        provider: SubscriberId,
        protocol: ProtocolId,
        consumer: SubscriberId,
    },
    ConsumerAppeared {
        provider: SubscriberId,
        protocol: ProtocolId,
        consumer: SubscriberId,
    },
}

pub struct PluginEngine<R: Runtime, P: Plugin, const MM: usize, const MG: usize, const MS: usize> {
    runtime: R,
    bus: FrameBus<MM, MG, MS, PluginData<R, P, MS>>,
    registry: ProtocolRegistry<MG>,
    data: Box<[PluginProtocolList; MS]>,
    pending: Option<ModuleToken>,
    id_to_id: HashMap<String, SubscriberId, FxBuildHasher>,

    system: Key<System<MS>>,
    system_protocol: ProtocolToken,
}

impl<R: Runtime, P: Plugin, const MM: usize, const MG: usize, const MS: usize>
    PluginEngine<R, P, MM, MG, MS>
{
    const FRAMES: NonZeroU32 = NonZeroU32::new(MM as u32).unwrap();

    fn setup_system_plugin(
        bus: &mut FrameBus<MM, MG, MS, PluginData<R, P, MS>>,
    ) -> (Key<System<MS>>, ProtocolToken) {
        let inc = IncBuf::default();
        let out = OutBuf::default();

        let key = bus
            .add_named_subscriber_with::<System<MS>>(
                inc.clone(),
                out.clone(),
                (
                    Package::new("", "", Version::new(0, 0, 0), "", "", alloc::vec![]),
                    unsafe {
                        PluginState::new(inc.as_dyn_buf(), out.as_dyn_buf(), out.as_dyn_buf())
                            .unwrap()
                    },
                ),
            )
            .unwrap_or_else(|_| unreachable!("Maximum subscribers cannot be zero."));

        debug_assert_eq!(key.id().as_u8(), 1);

        let token = bus
            .permissions()
            .create_protocol(ProvidedProtocol {
                provider: key.id(),
                local_protocol: SYSTEM_PROTOCOL,
                direction: ProtocolDirection::Both,
            })
            .unwrap_or_else(|_| unreachable!("Maximum protocols cannot be zero"));

        (key, token)
    }

    pub fn new(runtime: R) -> Self {
        let mut bus = FrameBus::default();
        let (key, system_protocol) = Self::setup_system_plugin(&mut bus);

        Self {
            bus,
            runtime,
            registry: ProtocolRegistry::default(),
            data: Box::new(core::array::from_fn(|_| PluginProtocolList::default())),
            pending: None,
            id_to_id: HashMap::default(),
            system: key,
            system_protocol,
        }
    }

    fn get_system(&self) -> &System<MS> {
        self.bus.get_named_subscriber(&self.system)
    }

    fn get_system_mut(&mut self) -> &mut System<MS> {
        self.bus.get_named_subscriber_mut(&self.system)
    }

    fn provide_system_protocol(&mut self, id: SubscriberId) {
        let _ = self.bus.permissions().set_permission(
            &self.system_protocol,
            ConsumeRequest {
                consumer: id,
                local_protocol: SYSTEM_PROTOCOL,
            },
        );
    }

    fn push_consume_commands(
        bus: &mut FrameBus<MM, MG, MS, PluginData<R, P, MS>>,
        queue: &mut Vec<Command>,
        consumer: SubscriberId,
        local_protocol: ProtocolId,
        token: &ProtocolToken,
    ) -> PermissionToken {
        let permission_token = bus.permissions().set_permission(
            token,
            ConsumeRequest {
                consumer,
                local_protocol,
            },
        );

        queue.push(Command::ProtocolDeclared {
            provider: token.provider(),
            protocol: token.local_id(),
            consumer,
        });
        queue.push(Command::ConsumerAppeared {
            provider: token.provider(),
            protocol: token.local_id(),
            consumer,
        });

        permission_token
    }

    fn provide_protocol(
        &mut self,
        queue: &mut Vec<Command>,
        provider: SubscriberId,
        protocol_id: ProtocolId,
        api: CheckedProtocolApi,
    ) -> Result<GlobalProtocolId, Error> {
        let request = ProvidedProtocol {
            provider,
            local_protocol: protocol_id,
            direction: ProtocolDirection::Both,
        };

        let context = match self
            .registry
            .get_state_mut(&api)
            .map(|state| core::mem::replace(state, State::None))
        {
            Some(State::None) | None => {
                let token = self.bus.permissions().create_protocol(request)?;
                self.registry.map_name_to_id(&api, &token);
                ProtocolContext::new(api, token)
            }
            Some(State::Allocated { access, token }) => ProtocolContext::from(
                api,
                self.bus.permissions().insert_protocol(request, token),
                access,
            ),
            Some(State::Used(context)) => {
                let error = ResolutionError::ProtocolAlreadyProvided {
                    protocol: context.protocol().name.clone().into_boxed_str(),
                    provider: self
                        .get_system()
                        .get_plugin_name(context.token().provider())
                        .into(),
                };
                self.registry.set_state(&api, State::Used(context));
                return Err(error.into());
            }
        };

        for (consumer, local_protocol) in context.consumer_list() {
            let permission_token = Self::push_consume_commands(
                &mut self.bus,
                queue,
                consumer,
                local_protocol,
                context.token(),
            );
            self.data[consumer.as_usize()]
                .protocols
                .push(Protocol::Consumed {
                    id: GlobalProtocolId(context.token().id()),
                    token: Some(permission_token),
                });
        }

        queue.push(Command::ProtocolDeclared {
            provider: context.token().provider(),
            protocol: context.token().local_id(),
            consumer: context.token().provider(),
        });

        let global_id = GlobalProtocolId(context.token().id());

        self.registry.return_state(global_id, State::Used(context));

        Ok(global_id)
    }

    fn consume_protocol(
        &mut self,
        queue: &mut Vec<Command>,
        plugin_id: SubscriberId,
        protocol_id: ProtocolId,
        api: CheckedProtocolApi,
    ) -> Result<(GlobalProtocolId, Option<PermissionToken>), Error> {
        let state = self.registry.get_state_mut(&api);
        match state {
            Some(State::None) | None => {
                let token = self.bus.permissions().alloc_protocol()?;
                self.registry.map_name_to_alloc_id(&api, &token);
                let mut access = AccessPolicy::new(&api.access);
                access.try_add_consumer(plugin_id, protocol_id);

                let id = token.id();
                self.registry
                    .set_state(&api, State::Allocated { access, token });
                log::debug!("Wait protocol provider");
                Ok((GlobalProtocolId(id), None))
            }

            Some(State::Allocated { access, token }) => {
                if access.try_add_consumer(plugin_id, protocol_id) {
                    log::debug!("Wait protocol provider");
                    return Ok((GlobalProtocolId(token.id()), None));
                }

                Err(ResolutionError::ProtocolIsBusy {
                    protocol: api.name.clone().into_boxed_str(),
                }
                .into())
            }
            Some(State::Used(context)) => {
                if context.try_add_consumer(plugin_id, protocol_id) {
                    let permission_token = Self::push_consume_commands(
                        &mut self.bus,
                        queue,
                        plugin_id,
                        protocol_id,
                        context.token(),
                    );

                    return Ok((
                        GlobalProtocolId(context.token().id()),
                        Some(permission_token),
                    ));
                }

                Err(ResolutionError::ProtocolIsBusy {
                    protocol: api.name.clone().into_boxed_str(),
                }
                .into())
            }
        }
    }

    fn apply_queue(&mut self, mut command: Vec<Command>) {
        for command in command.drain(..) {
            match command {
                Command::ProtocolDeclared {
                    provider,
                    protocol,
                    consumer,
                } => {
                    self.get_system_mut()
                        .send_protocol_declared(provider, protocol, consumer);
                }
                Command::ConsumerAppeared {
                    provider,
                    protocol,
                    consumer,
                } => {
                    self.get_system_mut()
                        .send_consumer_appeared(provider, protocol, consumer);
                }
            }
        }
    }

    fn send_system_frames(
        &mut self,
        command: Vec<Command>,
        id: SubscriberId,
        plugin_name: impl Into<smol_str::SmolStr>,
    ) {
        self.get_system_mut().add_plugin_name(id, plugin_name);
        self.provide_system_protocol(id);
        self.apply_queue(command);

        self.get_system_mut()
            .send_protocol_declared(SYSTEM_PLUGIN, SYSTEM_PROTOCOL, id);
    }

    fn resolve_dependencies(
        &mut self,
        list: Vec<PluginApi>,
        id: SubscriberId,
    ) -> Result<(PluginProtocolList, Vec<Command>), Error> {
        let mut queue = Vec::with_capacity(8);
        let mut data = PluginProtocolList::default();

        for api in list {
            let protocol = if api.provide {
                let id = self.provide_protocol(&mut queue, id, api.id, api.protocol)?;
                Protocol::Provided { id }
            } else {
                let (id, token) = self.consume_protocol(&mut queue, id, api.id, api.protocol)?;
                Protocol::Consumed { id, token }
            };

            data.protocols.push(protocol);
        }

        Ok((data, queue))
    }

    fn register_plugin(&mut self, context: ValidationContext<R, P>) -> Result<PluginKey, Error> {
        let (data, queue) = match self.resolve_dependencies(context.list, context.id.get()) {
            Ok(data) => data,
            Err(error) => {
                self.bus.dealloc_id(context.id);
                return Err(error);
            }
        };

        let id = context.id.get();
        self.send_system_frames(queue, id, context.package.name());
        self.data[id.as_usize()] = data;

        let key = match context.module {
            ModuleType::Plugin { data } => {
                self.bus
                    .insert_subscriber(context.id, |inc, out| PluginData {
                        manifest: context.package,
                        kind: PluginType::Custom(unsafe {
                            PluginState::new(inc.as_dyn_buf(), out.as_dyn_buf(), data).unwrap()
                        }),
                    })
            }
            ModuleType::Module { mut module } => {
                let (inc, out) = self
                    .runtime
                    .get_module_bufferes(Self::FRAMES, &mut module)
                    .map_err(|e| Error::Other(e.into()))?;

                let inc = inc.as_inc_buf().unwrap();
                let out = out.as_dyn_buf().unwrap();

                self.runtime
                    .init_module(&mut module)
                    .map_err(|e| Error::Other(Box::new(e)))?;

                self.bus.insert_subscriber_with(
                    inc,
                    out,
                    context.id,
                    PluginData {
                        manifest: context.package,
                        kind: PluginType::Module(module),
                    },
                )
            }
        };

        Ok(PluginKey(key))
    }

    pub fn unregister_plugin(&mut self, key: PluginKey) -> Result<(), Error> {
        let mut to_send_disappeared = Vec::new();
        let mut to_send_undeclared = Vec::new();

        let id = key.0.id();
        self.get_system_mut().remove_plugin_name(id);
        self.bus.remove_subscriber(key.0)?;

        let PluginProtocolList { protocols } = core::mem::take(&mut self.data[id.as_usize()]);

        for protocol in protocols {
            match protocol {
                Protocol::Consumed {
                    id: global_id,
                    token: _,
                } => {
                    let protocol = self.registry.get_context_mut(global_id);
                    protocol.remove_consumer(id);
                    to_send_disappeared
                        .push((protocol.token().provider(), protocol.token().local_id()));
                }
                Protocol::Provided { id } => {
                    let context = self.registry.undeclare_protocol(id);
                    to_send_undeclared.push(context);
                }
            }
        }

        for (provider, protocol) in to_send_disappeared {
            self.get_system_mut()
                .send_consumer_disappeared(provider, protocol, id);
        }

        for context in to_send_undeclared {
            let token = context.token();
            for (consumer, _) in context.consumer_list() {
                self.get_system_mut().send_protocol_undeclared(
                    token.provider(),
                    token.local_id(),
                    consumer,
                );

                let index = self.data[consumer.as_usize()]
                    .protocols
                    .iter()
                    .enumerate()
                    .find_map(|(i, p)| match p {
                        Protocol::Consumed { id, .. } => {
                            if id.0 == token.id() {
                                Some(i)
                            } else {
                                None
                            }
                        }
                        Protocol::Provided { .. } => unreachable!(),
                    })
                    .unwrap();

                let protocol = self.data[consumer.as_usize()].protocols.swap_remove(index);
                let Protocol::Consumed { token, .. } = protocol else {
                    unreachable!();
                };
                self.bus.permissions().unset_permission(token.unwrap());
            }
            self.bus.permissions().remove_protocol(context.take_token());
        }

        Ok(())
    }

    fn allocate_id(&mut self) -> Result<AllocatedId, Error> {
        self.bus.alloc_id().map_err(Error::Bus)
    }

    fn setup_plugin(
        &mut self,
        api: impl FnOnce() -> Result<(Api, ModuleType<R, P>), Error>,
    ) -> Result<PluginKey, Error> {
        let (api, module) = api()?;

        let id = self.allocate_id()?;
        let context = ValidationContext {
            module,
            id,
            package: api.manifest,
            list: api.list,
        };

        self.register_plugin(context)
    }

    fn handle_ready_plugin(&mut self, mut module: R::Module) -> Result<PluginKey, Error> {
        self.setup_plugin(|| {
            let mut scanner = <R::Module as Module>::ApiScanner::default();
            Api::scan(&mut module, &mut scanner)
                .map(|a| (a, ModuleType::Module { module }))
                .map_err(|e| Error::Other(Box::new(e)))
        })
    }

    /// Attempts to register a native plugin.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - Plugin dependencies cannot be resolved.
    /// - The maximum number of plugins has been reached.
    /// - A [`Runtime`] [`error`](Runtime::Error) occurs.
    pub fn register_host_plugin<S: ApiScanner<Module = ()>>(
        &mut self,
        data: P::CustomData,
    ) -> Result<PluginKey, Error> {
        self.setup_plugin(|| {
            Api::scan(&mut (), &mut S::default())
                .map(|a| (a, ModuleType::Plugin { data }))
                .map_err(|e| Error::Other(Box::new(e)))
        })
    }

    fn poll_pending_module(&mut self, token: ModuleToken) -> Result<(), Error> {
        match self.runtime.poll_module(token) {
            Ok(PollStatus::Ok(module)) => {
                self.pending = None;
                self.handle_ready_plugin(module)?;
            }
            Ok(PollStatus::Pending) => {}
            Ok(PollStatus::Drop) => {
                self.pending = None;
            }
            Err(error) => {
                self.pending = None;
                return Err(Error::Other(Box::new(error)));
            }
        }

        Ok(())
    }

    fn poll_runtime(&mut self) -> Result<(), Error> {
        self.runtime.tick();

        if let Some(token) = self.pending {
            self.poll_pending_module(token)?;
            return Ok(());
        }

        let Some(ModuleEvent { token, event }) = self.runtime.poll_event() else {
            return Ok(());
        };

        match event {
            InEvent::Load => {
                self.pending = Some(token);
                self.poll_pending_module(token)?;
            }
            InEvent::Unload | InEvent::Reload | InEvent::Panic => {}
        }
        Ok(())
    }

    /// Advances the engine by polling [`Runtime`] events and ticking the bus
    /// `roundtrip` times.
    ///
    /// Errors are expected during normal operation and do not interrupt
    /// execution. Callers may log, discard, or handle them as needed.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - Plugin dependencies cannot be resolved.
    /// - The maximum number of plugins has been reached.
    /// - A [`Runtime`] [`error`](Runtime::Error) occurs.
    pub fn tick(&mut self, roundtrip: NonZeroU8) -> Result<(), Error> {
        let result = self.poll_runtime();
        for _ in 0..roundtrip.get() {
            self.bus.tick();
        }
        result
    }

    pub fn get_plugin(&self, id: SubscriberId) -> Option<&PluginData<R, P, MS>> {
        self.bus.get_subscriber(id)
    }

    pub fn get_plugin_mut(&mut self, id: SubscriberId) -> Option<&mut PluginData<R, P, MS>> {
        self.bus.get_subscriber_mut(id)
    }

    pub fn plugins(&self) -> impl Iterator<Item = &PluginData<R, P, MS>> {
        self.bus.subscriber_list()
    }

    pub fn loaded_plugins(&self) -> u8 {
        self.bus.subscribers()
    }

    pub const fn protocol_registry(&self) -> &ProtocolRegistry<MG> {
        &self.registry
    }

    pub const fn runtime(&self) -> &R {
        &self.runtime
    }

    pub const fn runtime_mut(&mut self) -> &mut R {
        &mut self.runtime
    }
}
