use alloc::{boxed::Box, string::String, vec::Vec};
use core::num::NonZeroU8;

use creamy_engine_core::{
    InEvent, Module, ModuleEvent, ModuleToken, PollStatus, Runtime,
    bus::{
        AllocatedId, MessageBus, SubscriberLookupData,
        core::{
            SubscriberId,
            buffer::{IncBuf, OutBuf},
        },
    },
    manifest::{Package, Version},
    scanner::ApiScanner,
};
use creamy_sdk::{ProtocolId, api::Plugin, state::PluginState};
use rustc_hash::FxHashMap;

use crate::{
    GlobalProtocolId,
    driver::EngineBusDriver,
    error::{Error, PluginError},
    plugin::{PluginData, PluginType},
    registry::{Owner, ProtocolRegistry},
    scanner::{Api, CheckedProtocolApi, PluginApi},
    system::System,
};

const SYSTEM_PLUGIN: SubscriberId = SubscriberId::new(NonZeroU8::new(1).unwrap());
pub const SYSTEM_PROTOCOL: ProtocolId = ProtocolId::new_u8(1).unwrap();
const SYSTEM_OWNER: Owner = Owner::new(SYSTEM_PLUGIN, SYSTEM_PROTOCOL);

/*
 * Load a package
 * Init a plugin
 * Add to the bus
 * Resolve dependencies
 * Send system messages
 * Finish the plugin initialization
 */

/*
 * Unload a plugin
 * Remove from the bus
 * Send system messages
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

struct Protocol {
    id: GlobalProtocolId,
    provide: bool,
}

#[derive(Default)]
struct PluginProtocolList {
    protocols: Vec<Protocol>,
}

enum Command {
    ProtocolDeclared {
        owner: Owner,
        consumer: SubscriberId,
    },
    ConsumerAppeared {
        owner: Owner,
        consumer: SubscriberId,
    },
    ProvideApi {
        plugin: SubscriberId,
        request: SubscriberLookupData,
    },
}

pub struct PluginEngine<
    R: Runtime<MM>,
    H: Plugin,
    const MM: usize,
    const MG: usize,
    const MS: usize,
> {
    runtime: R,
    bus: MessageBus<EngineBusDriver<MS>, MM, MG, MS, PluginData<R, H, MM, MS>>,
    registry: ProtocolRegistry,
    errors: Vec<PluginError>,
    data: Box<[PluginProtocolList; MS]>,
    pending: Option<ModuleToken>,
    id_to_id: FxHashMap<String, SubscriberId>,
}

impl<R: Runtime<MM>, P: Plugin, const MM: usize, const MG: usize, const MS: usize>
    PluginEngine<R, P, MM, MG, MS>
{
    pub fn new(runtime: R) -> Self {
        let bus = MessageBus::new(EngineBusDriver::new());

        let mut instance = Self {
            bus,
            runtime,
            registry: ProtocolRegistry::default(),
            errors: Vec::with_capacity(32),
            data: Box::new(core::array::from_fn(|_| PluginProtocolList::default())),
            pending: None,
            id_to_id: FxHashMap::default(),
        };

        instance.setup_system_plugin();
        instance
    }

    fn setup_system_plugin(&mut self) {
        let inc = IncBuf::default();
        let out = OutBuf::default();

        self.bus
            .add_subscriber_with(
                inc.clone(),
                out.clone(),
                PluginData {
                    manifest: Package::new("", "", Version::new(0, 0, 0), "", "", alloc::vec![]),
                    kind: PluginType::System(
                        PluginState::new(inc.as_dyn_buf(), out.as_dyn_buf(), out.as_dyn_buf())
                            .unwrap(),
                    ),
                },
            )
            .unwrap_or_else(|_| unreachable!("Maximum subscribers cannot be zero."));

        self.bus.get_driver_mut().provide_api(
            SYSTEM_PLUGIN,
            SubscriberLookupData {
                consumer_protocol_id: SYSTEM_PROTOCOL.as_u8(),
                provider_protocol_id: SYSTEM_PROTOCOL.as_u8(),
                provider_id: SYSTEM_PLUGIN,
            },
        );
    }

    fn get_system(&self) -> &System<MS> {
        const UNREACHABLE: &str =
            "System plugin is registered when the engine instance is created.";

        let plugin = self
            .bus
            .get_subscriber(SYSTEM_PLUGIN)
            .unwrap_or_else(|| unreachable!("{UNREACHABLE}"));

        match &plugin.kind {
            PluginType::System(s) => s,
            PluginType::Custom(_) | PluginType::Module(_) => unreachable!("{UNREACHABLE}"),
        }
    }

    fn get_system_mut(&mut self) -> &mut System<MS> {
        const UNREACHABLE: &str =
            "System plugin is registered when the engine instance is created.";

        let plugin = self
            .bus
            .get_subscriber_mut(SYSTEM_PLUGIN)
            .unwrap_or_else(|| unreachable!("{UNREACHABLE}"));

        match &mut plugin.kind {
            PluginType::System(s) => s,
            PluginType::Custom(_) | PluginType::Module(_) => unreachable!("{UNREACHABLE}"),
        }
    }

    fn provide_system_protocol(&mut self, id: SubscriberId) {
        self.bus.get_driver_mut().provide_api(
            id,
            SubscriberLookupData {
                consumer_protocol_id: SYSTEM_PROTOCOL.as_u8(),
                provider_protocol_id: SYSTEM_PROTOCOL.as_u8(),
                provider_id: SYSTEM_PLUGIN,
            },
        );
    }

    fn push_consume_commands(
        queue: &mut Vec<Command>,
        consumer: SubscriberId,
        local_protocol_id: ProtocolId,
        owner: Owner,
    ) {
        queue.push(Command::ProvideApi {
            plugin: consumer,
            request: SubscriberLookupData {
                consumer_protocol_id: local_protocol_id.as_u8(),
                provider_protocol_id: owner.protocol_id().as_u8(),
                provider_id: owner.provider_id(),
            },
        });

        queue.push(Command::ProtocolDeclared { owner, consumer });
        queue.push(Command::ConsumerAppeared { owner, consumer });
    }

    fn provide_protocol(
        &mut self,
        queue: &mut Vec<Command>,
        provider: SubscriberId,
        protocol_id: ProtocolId,
        api: CheckedProtocolApi,
    ) -> Result<GlobalProtocolId, PluginError> {
        let (global_id, context) = self.registry.try_get_or_declare_protocol(api)?;

        let owner = Owner::new(provider, protocol_id);
        if !context.try_set_owner(owner) {
            let owner = context.get_owner();
            return Err(PluginError::ProtocolAlreadyProvided {
                protocol: context.protocol().name.clone().into_boxed_str(),
                provider: self
                    .get_system()
                    .get_plugin_name(owner.provider_id())
                    .into(),
            });
        }

        for (consumer, local_protocol_id) in context.consumer_list() {
            Self::push_consume_commands(queue, consumer, local_protocol_id, owner);
        }

        queue.push(Command::ProtocolDeclared {
            owner,
            consumer: owner.provider_id(),
        });

        Ok(global_id)
    }

    fn consume_protocol(
        &mut self,
        queue: &mut Vec<Command>,
        plugin_id: SubscriberId,
        protocol_id: ProtocolId,
        api: CheckedProtocolApi,
    ) -> Result<GlobalProtocolId, PluginError> {
        let (global_id, context) = self.registry.try_get_or_declare_protocol(api)?;

        if !context.try_add_consumer(plugin_id, protocol_id) {
            return Err(PluginError::ProtocolIsBusy {
                protocol: context.protocol().name.clone().into_boxed_str(),
            });
        }

        if let Some(owner) = context.try_get_owner() {
            Self::push_consume_commands(queue, plugin_id, protocol_id, owner);
        } else {
            log::debug!("Wait protocol provider");
        }

        Ok(global_id)
    }

    fn apply_queue(&mut self, mut command: Vec<Command>) {
        for command in command.drain(..) {
            match command {
                Command::ProtocolDeclared { owner, consumer } => {
                    self.get_system_mut()
                        .send_protocol_declared(owner, consumer);
                }
                Command::ConsumerAppeared { owner, consumer } => {
                    self.get_system_mut()
                        .send_consumer_appeared(owner, consumer);
                }
                Command::ProvideApi { plugin, request } => {
                    self.bus.get_driver_mut().provide_api(plugin, request);
                    self.bus.update_lookup_table(plugin);
                }
            }
        }
    }

    fn send_system_messages(
        &mut self,
        command: Vec<Command>,
        id: SubscriberId,
        plugin_name: impl Into<smol_str::SmolStr>,
    ) {
        self.get_system_mut().add_plugin_name(id, plugin_name);
        self.provide_system_protocol(id);
        self.apply_queue(command);

        //self.bus.update_lookup_table(id);
        self.bus.update_lookup_table(SYSTEM_PLUGIN);
        self.get_system_mut()
            .send_protocol_declared(SYSTEM_OWNER, id);
    }

    fn resolve_dependencies(
        &mut self,
        list: Vec<PluginApi>,
        id: SubscriberId,
    ) -> Result<(PluginProtocolList, Vec<Command>), PluginError> {
        let mut queue = Vec::with_capacity(8);
        let mut data = PluginProtocolList::default();

        for api in list {
            let global_id = if api.provide {
                self.provide_protocol(&mut queue, id, api.id, api.protocol)
            } else {
                self.consume_protocol(&mut queue, id, api.id, api.protocol)
            }?;

            data.protocols.push(Protocol {
                id: global_id,
                provide: api.provide,
            });
        }

        Ok((data, queue))
    }

    fn register_plugin(
        &mut self,
        context: ValidationContext<R, P, MM, MS>,
    ) -> Result<SubscriberId, PluginError> {
        let (data, queue) = match self.resolve_dependencies(context.list, context.id.get()) {
            Ok(data) => data,
            Err(error) => {
                self.bus.dealloc_id(context.id);
                return Err(error);
            }
        };

        let id = context.id.get();
        self.send_system_messages(queue, id, context.package.name());
        self.data[id.as_usize()] = data;

        let id = match context.module {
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
                let inc = unsafe { IncBuf::<MM>::from_ptr(module.incoming_ptr(), false) };
                let out = unsafe { OutBuf::<MM>::from_ptr(module.outgoing_ptr(), false) };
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

        Ok(id)
    }

    pub fn unregister_plugin(&mut self, id: SubscriberId) -> Result<(), Error> {
        let mut to_send_disappeared = Vec::new();
        let mut to_send_undeclared = Vec::new();

        self.get_system_mut().remove_plugin_name(id);
        self.bus.remove_subscriber(id)?;
        let PluginProtocolList {
            protocols: models, ..
        } = core::mem::take(&mut self.data[id.as_usize()]);
        for Protocol {
            id: global_id,
            provide,
        } in models
        {
            if provide {
                let context = self.registry.undeclare_protocol(global_id);
                to_send_undeclared.push(context);
            } else {
                let protocol = self.registry.get_mut_protocol_context(global_id);
                protocol.remove_consumer(id);
                to_send_disappeared.push(protocol.get_owner());
            }
        }

        for owner in to_send_disappeared {
            self.get_system_mut().send_consumer_disappeared(owner, id);
        }

        for context in to_send_undeclared {
            let owner = context.get_owner();
            for (consumer, _) in context.consumer_list() {
                self.get_system_mut()
                    .send_protocol_undeclared(owner, consumer);
            }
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
    ) -> Option<SubscriberId> {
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
            Ok(id) => Some(id),
            Err(error) => {
                self.errors.push(error);
                None
            }
        }
    }

    fn handle_ready_plugin(&mut self, mut module: R::Module) {
        self.setup_plugin(|| {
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
    ) -> Option<SubscriberId> {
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

    pub const fn protocol_registry(&self) -> &ProtocolRegistry {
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
