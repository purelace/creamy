#![allow(clippy::needless_pass_by_value)]

use alloc::{boxed::Box, string::String, vec::Vec};
use core::num::NonZeroU8;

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
    error::{Error, PluginError},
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

enum ModuleType<R, P, const MM: usize, const MS: usize>
where
    R: Runtime<MM>,
    P: Plugin,
{
    Module { module: R::Module },
    Plugin { data: P::CustomData },
}

struct ValidationContext<R, P, const MM: usize, const MS: usize>
where
    R: Runtime<MM>,
    P: Plugin,
{
    module: ModuleType<R, P, MM, MS>,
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

pub struct PluginEngine<
    R: Runtime<MM>,
    P: Plugin,
    const MM: usize,
    const MG: usize,
    const MS: usize,
> {
    runtime: R,
    bus: FrameBus<MM, MG, MS, PluginData<R, P, MM, MS>>,
    registry: ProtocolRegistry<MG>,
    errors: Vec<PluginError>,
    data: Box<[PluginProtocolList; MS]>,
    pending: Option<ModuleToken>,
    id_to_id: HashMap<String, SubscriberId, FxBuildHasher>,

    system: Key<System<MS>>,
    system_protocol: ProtocolToken,
}

impl<R: Runtime<MM>, P: Plugin, const MM: usize, const MG: usize, const MS: usize>
    PluginEngine<R, P, MM, MG, MS>
{
    fn setup_system_plugin(
        bus: &mut FrameBus<MM, MG, MS, PluginData<R, P, MM, MS>>,
    ) -> (Key<System<MS>>, ProtocolToken) {
        let inc = IncBuf::default();
        let out = OutBuf::default();

        let key = bus
            .add_named_subscriber_with::<System<MS>>(
                inc.clone(),
                out.clone(),
                (
                    Package::new("", "", Version::new(0, 0, 0), "", "", alloc::vec![]),
                    PluginState::new(inc.as_dyn_buf(), out.as_dyn_buf(), out.as_dyn_buf()).unwrap(),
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
            .unwrap_or_else(|| unreachable!("Maximum protocols cannot be zero"));

        (key, token)
    }

    pub fn new(runtime: R) -> Self {
        let mut bus = FrameBus::default();
        let (key, system_protocol) = Self::setup_system_plugin(&mut bus);

        Self {
            bus,
            runtime,
            registry: ProtocolRegistry::default(),
            errors: Vec::with_capacity(32),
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
        bus: &mut FrameBus<MM, MG, MS, PluginData<R, P, MM, MS>>,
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
    ) -> Result<GlobalProtocolId, PluginError> {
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
                let token = self.bus.permissions().create_protocol(request).unwrap();
                self.registry.map_name_to_id(&api, &token);
                ProtocolContext::new(api, token)
            }
            Some(State::Allocated { access, token }) => ProtocolContext::from(
                api,
                self.bus.permissions().insert_protocol(request, token),
                access,
            ),
            Some(State::Used(context)) => {
                let error = PluginError::ProtocolAlreadyProvided {
                    protocol: context.protocol().name.clone().into_boxed_str(),
                    provider: self
                        .get_system()
                        .get_plugin_name(context.token().provider())
                        .into(),
                };
                self.registry.set_state(&api, State::Used(context));
                return Err(error);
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
    ) -> Result<(GlobalProtocolId, Option<PermissionToken>), PluginError> {
        let state = self.registry.get_state_mut(&api);
        match state {
            Some(State::None) | None => {
                let token = self.bus.permissions().alloc_protocol().unwrap();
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

                Err(PluginError::ProtocolIsBusy {
                    protocol: api.name.clone().into_boxed_str(),
                })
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

                Err(PluginError::ProtocolIsBusy {
                    protocol: api.name.clone().into_boxed_str(),
                })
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
    ) -> Result<(PluginProtocolList, Vec<Command>), PluginError> {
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

    fn register_plugin(
        &mut self,
        context: ValidationContext<R, P, MM, MS>,
    ) -> Result<PluginKey, PluginError> {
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
                        kind: PluginType::Custom(
                            PluginState::new(inc.as_dyn_buf(), out.as_dyn_buf(), data).unwrap(),
                        ),
                    })
            }
            ModuleType::Module { module } => {
                let inc = module.inc_buf();
                let out = module.out_buf();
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

        //TODO: обнулить слайсы в lookup table

        Ok(())
    }

    fn allocate_id(&mut self) -> Option<AllocatedId> {
        match self.bus.alloc_id().map_err(Error::Bus) {
            Ok(id) => Some(id),
            Err(error) => {
                log::error!("{error}");
                None
            }
        }
    }

    fn setup_plugin(
        &mut self,
        api: impl FnOnce() -> Option<(Api, ModuleType<R, P, MM, MS>)>,
    ) -> Option<PluginKey> {
        let (api, module) = api()?;

        //if self.id_to_id.contains_key(&api.manifest.id) {
        //
        //}

        let id = self.allocate_id()?;
        let context = ValidationContext {
            module,
            id,
            package: api.manifest,
            list: api.list,
        };

        match self.register_plugin(context) {
            Ok(key) => Some(key),
            Err(error) => {
                self.errors.push(error);
                None
            }
        }
    }

    fn handle_ready_plugin(&mut self, mut module: R::Module) {
        //TODO
        let _ = self.setup_plugin(|| {
            let mut scanner = <R::Module as Module<MM>>::ApiScanner::default();
            match Api::scan(&mut module, &mut scanner) {
                Ok(api) => Some((api, ModuleType::Module { module })),
                Err(error) => {
                    log::error!("{error}");
                    None
                }
            }
        });
    }

    pub fn register_host_plugin<S: ApiScanner<Module = ()>>(
        &mut self,
        data: P::CustomData,
    ) -> Option<PluginKey> {
        self.setup_plugin(|| match Api::scan(&mut (), &mut S::default()) {
            Ok(api) => Some((api, ModuleType::Plugin { data })),
            Err(error) => {
                log::error!("{error}");
                None
            }
        })
    }

    fn poll_pending_module(&mut self, token: ModuleToken) {
        match self.runtime.poll_module(token) {
            Ok(PollStatus::Ok(module)) => {
                self.pending = None;
                self.handle_ready_plugin(module);
            }
            Ok(PollStatus::Pending) => {}
            Ok(PollStatus::Drop) => {
                self.pending = None;
            }
            Err(error) => {
                self.pending = None;
                log::error!("{error}");
            }
        }
    }

    fn poll_runtime(&mut self) {
        self.runtime.tick();

        if let Some(token) = self.pending {
            self.poll_pending_module(token);
            return;
        }

        let Some(ModuleEvent { token, event }) = self.runtime.poll_event() else {
            return;
        };

        match event {
            InEvent::Load => {
                self.pending = Some(token);
                self.poll_pending_module(token);
            }
            InEvent::Unload | InEvent::Reload | InEvent::Panic => {}
        }
    }

    pub fn tick(&mut self, roundtrip: NonZeroU8) {
        self.poll_runtime();
        for _ in 0..roundtrip.get() {
            self.bus.tick();
        }
    }

    pub fn get_plugin(&self, id: SubscriberId) -> Option<&PluginData<R, P, MM, MS>> {
        self.bus.get_subscriber(id)
    }

    pub fn get_plugin_mut(&mut self, id: SubscriberId) -> Option<&mut PluginData<R, P, MM, MS>> {
        self.bus.get_subscriber_mut(id)
    }

    pub fn plugins(&self) -> impl Iterator<Item = &PluginData<R, P, MM, MS>> {
        self.bus.subscriber_list()
    }

    pub fn loaded_plugins(&self) -> u8 {
        self.bus.subscribers()
    }

    pub const fn protocol_registry(&self) -> &ProtocolRegistry<MG> {
        &self.registry
    }

    pub const fn errors(&mut self) -> &mut Vec<PluginError> {
        &mut self.errors
    }

    pub const fn runtime(&self) -> &R {
        &self.runtime
    }

    pub const fn runtime_mut(&mut self) -> &mut R {
        &mut self.runtime
    }
}
