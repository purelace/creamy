use core::num::NonZeroU8;
use std::num::NonZeroU32;

use creamy::{define_engine, engine::PluginKey, error::Error};
use creamy_engine_core::{
    EngineEvent, InEvent, ModuleEvent, ModuleToken, PollStatus, Runtime, TokenGenerator,
    bus::core::buffer::{DynIncBuf, DynOutBuf},
};
use tracing_subscriber::filter::LevelFilter;

use self::{executor::math::Operation, plugin::Executor, provider::Calculator};

include!(concat!(env!("OUT_DIR"), "/math_provider.rs"));
include!(concat!(env!("OUT_DIR"), "/math_plugin.rs"));

mod plugin {

    use creamy_engine_core::Module;
    use creamy_sdk::{
        Sender,
        api::{Panic, Plugin},
        state::PluginState,
    };

    use crate::{
        IncBuf, OutBuf,
        executor::{
            dispatcher::{Dispatcher, FrameHandler},
            math::{Execute, ExecutionResult, Operation, SelectOperation},
            metadata::Scanner,
        },
    };

    impl core::fmt::Display for Operation {
        fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            let value = match self {
                Operation::Add => "+",
                Operation::Sub => "-",
                Operation::Mul => "*",
                Operation::Div => "/",
            };

            write!(f, "{value}")
        }
    }

    pub struct Operator {
        sender: Sender<Panic>,
        operation: Operation,
    }

    impl Plugin for Operator {
        type CustomData = Operation;
        type Delegate = Dispatcher<Self>;
        type OnOverflow = Panic;

        fn init(sender: Sender<Self::OnOverflow>, operation: Self::CustomData) -> Option<Self> {
            log::info!("Operator `{operation}` initialized");
            Some(Self { sender, operation })
        }

        fn sender(&mut self) -> &mut Sender<Self::OnOverflow> {
            &mut self.sender
        }
    }

    impl FrameHandler for Operator {
        fn on_math_protocol_enabled(&mut self) {
            log::info!("Math protocol enabled");
            self.sender.send(SelectOperation {
                operation: self.operation,
            });
        }

        fn handle_execute(&mut self, frame: Execute) {
            let result = match frame.operator {
                Operation::Add => frame.operand_a + frame.operand_b,
                Operation::Sub => frame.operand_a - frame.operand_b,
                Operation::Mul => frame.operand_a * frame.operand_b,
                Operation::Div => frame.operand_a / frame.operand_b,
            };

            self.sender.send(ExecutionResult { result });
        }
    }

    pub struct Executor {
        pub inc: IncBuf,
        pub out: OutBuf,
        state: PluginState<Operator>,
    }

    impl Executor {
        pub fn new(operation: Operation) -> Self {
            let inc = IncBuf::new();
            let out = OutBuf::default();

            Self {
                inc: inc.clone(),
                out: out.clone(),
                state: unsafe {
                    PluginState::new(inc.as_dyn_buf(), out.as_dyn_buf(), operation).unwrap()
                },
            }
        }
    }

    impl Module for Executor {
        type ApiScanner = Scanner<Self>;

        fn notify(&mut self) {
            self.state.notify();
        }
    }
}

mod provider {
    use std::collections::HashMap;

    use creamy_sdk::{
        Sender, SubscriberId,
        api::{Panic, Plugin},
        frame::Metadata,
    };

    use crate::calculator::{
        dispatcher::{Dispatcher, FrameHandler},
        math::{Execute, ExecutionResult, Operation, SelectOperation},
    };

    pub struct Calculator {
        sender: Sender<Panic>,
        metadata: Metadata,
        map: HashMap<Operation, SubscriberId>,
        pub result: Option<u64>,
    }

    impl Calculator {
        fn get(&self, operation: Operation) -> SubscriberId {
            *self.map.get(&operation).expect("Executor not inititalized")
        }

        pub fn add(&mut self, a: u64, b: u64) {
            let id = self.get(Operation::Add);
            self.sender.send_to(
                Execute {
                    operand_a: a,
                    operand_b: b,
                    operator: Operation::Add,
                },
                &[id],
            );
        }

        pub fn subtract(&mut self, a: u64, b: u64) {
            let id = self.get(Operation::Sub);
            self.sender.send_to(
                Execute {
                    operand_a: a,
                    operand_b: b,
                    operator: Operation::Sub,
                },
                &[id],
            );
        }

        pub fn multiply(&mut self, a: u64, b: u64) {
            let id = self.get(Operation::Mul);
            self.sender.send_to(
                Execute {
                    operand_a: a,
                    operand_b: b,
                    operator: Operation::Mul,
                },
                &[id],
            );
        }

        pub fn divide(&mut self, a: u64, b: u64) {
            let id = self.get(Operation::Div);
            self.sender.send_to(
                Execute {
                    operand_a: a,
                    operand_b: b,
                    operator: Operation::Div,
                },
                &[id],
            );
        }
    }

    impl Plugin for Calculator {
        type CustomData = ();
        type Delegate = Dispatcher<Self>;
        type OnOverflow = Panic;

        fn init(sender: Sender<Self::OnOverflow>, (): Self::CustomData) -> Option<Self> {
            log::info!("Calculator initialized");
            Some(Calculator {
                sender,
                metadata: Metadata::DEFAULT,
                map: HashMap::with_capacity(4),
                result: None,
            })
        }

        fn sender(&mut self) -> &mut Sender<Self::OnOverflow> {
            &mut self.sender
        }
    }

    impl FrameHandler for Calculator {
        fn store_metadata(&mut self, metadata: Metadata) {
            self.metadata = metadata;
        }

        fn handle_execution_result(&mut self, frame: ExecutionResult) {
            self.result = Some(frame.result);
            log::warn!("Result: {}", frame.result);
        }

        fn handle_select_operation(&mut self, frame: SelectOperation) {
            log::warn!("Operation `{:#?}` registered", frame.operation);
            self.map.insert(frame.operation, self.metadata.sender);
        }
    }
}

define_engine! {
    max_frames: 1024,
    max_protocols: 32,
    max_subscribers: 32,
}

#[derive(Default)]
struct Solver {
    generator: TokenGenerator,
    queue: Vec<Executor>,
}

impl Runtime for Solver {
    type Error = !;
    type Module = Executor;

    fn get_module_bufferes(
        &mut self,
        _frames: NonZeroU32,
        from: &mut Self::Module,
    ) -> Result<(DynIncBuf, DynOutBuf), Self::Error> {
        unsafe { Ok((from.inc.as_dyn_buf(), from.out.as_dyn_buf())) }
    }

    fn init_module(&mut self, _: &mut Self::Module) -> Result<(), Self::Error> {
        Ok(())
    }

    fn tick(&mut self) {}

    fn handle_event(&mut self, _event: EngineEvent) {}

    fn poll_event(&mut self) -> Option<ModuleEvent> {
        if self.queue.is_empty() {
            return None;
        }

        Some(ModuleEvent {
            token: self.generator.issue()?,
            event: InEvent::Load,
        })
    }

    fn poll_module(&mut self, _: ModuleToken) -> Result<PollStatus<Self::Module>, Self::Error> {
        Ok(PollStatus::Ok(self.queue.pop().expect(
            "engine guarantees 1:1 call between take_event and take_module",
        )))
    }
}

type Engine = PluginEngine<Solver, Calculator>;
const ROUNDTRIP: NonZeroU8 = NonZeroU8::new(2).unwrap();

fn init_logs() {
    let _ = tracing_subscriber::fmt()
        .with_target(false)
        .with_max_level(LevelFilter::DEBUG)
        .try_init();
}

fn init_calculator(engine: &mut Engine) -> PluginKey {
    engine
        .register_host_plugin::<calculator::metadata::Scanner<()>>(())
        .unwrap()
}

fn init_executor(engine: &mut Engine, operation: Operation) {
    engine.runtime_mut().queue.push(Executor::new(operation));
}

fn get_calc_mut<'a>(engine: &'a mut Engine, key: &PluginKey) -> &'a mut Calculator {
    engine
        .get_plugin_mut(key.id())
        .unwrap()
        .inner_mut()
        .as_custom_mut()
}

fn tick(engine: &mut Engine) -> Result<(), Error> {
    engine.tick(ROUNDTRIP)
}

#[test]
fn init_in_one_frame_and_execute() -> Result<(), Error> {
    init_logs();
    let mut engine = Engine::new(Solver::default());

    let calc_key = init_calculator(&mut engine);
    init_executor(&mut engine, Operation::Div);

    tick(&mut engine)?;

    get_calc_mut(&mut engine, &calc_key).divide(100, 10);
    tick(&mut engine)?;

    let calc = get_calc_mut(&mut engine, &calc_key);
    assert_eq!(calc.result, Some(10));
    Ok(())
}

#[test]
fn init_in_multiple_frames_and_execute() -> Result<(), Error> {
    init_logs();
    let mut engine = Engine::new(Solver::default());

    let calc_key = init_calculator(&mut engine);
    tick(&mut engine)?;

    init_executor(&mut engine, Operation::Div);
    tick(&mut engine)?;

    get_calc_mut(&mut engine, &calc_key).divide(100, 10);
    tick(&mut engine)?;

    let calc = get_calc_mut(&mut engine, &calc_key);
    assert_eq!(calc.result, Some(10));
    Ok(())
}

#[test]
fn init_reverse_in_one_frame_and_execute() -> Result<(), Error> {
    init_logs();
    let mut engine = Engine::new(Solver::default());

    init_executor(&mut engine, Operation::Mul);
    let calc_key = init_calculator(&mut engine);

    tick(&mut engine)?;

    get_calc_mut(&mut engine, &calc_key).multiply(25, 4);
    tick(&mut engine)?;

    let calc = get_calc_mut(&mut engine, &calc_key);
    assert_eq!(calc.result, Some(100));

    Ok(())
}

#[test]
fn init_reverse_in_multiple_frames_and_execute() -> Result<(), Error> {
    init_logs();
    let mut engine = Engine::new(Solver::default());

    init_executor(&mut engine, Operation::Add);
    tick(&mut engine)?;

    let calc_key = init_calculator(&mut engine);
    tick(&mut engine)?;

    get_calc_mut(&mut engine, &calc_key).add(1000, 337);
    tick(&mut engine)?;

    let calc = get_calc_mut(&mut engine, &calc_key);
    assert_eq!(calc.result, Some(1337));

    Ok(())
}

#[test]
fn init_multiple_reverse_and_execute() -> Result<(), Error> {
    init_logs();
    let mut engine = Engine::new(Solver::default());

    init_executor(&mut engine, Operation::Add);
    init_executor(&mut engine, Operation::Sub);
    init_executor(&mut engine, Operation::Div);
    init_executor(&mut engine, Operation::Mul);
    let calc_key = init_calculator(&mut engine);

    // One plugin/tick
    tick(&mut engine)?; // 2
    tick(&mut engine)?; // 4
    tick(&mut engine)?; // 5
    tick(&mut engine)?; // run

    get_calc_mut(&mut engine, &calc_key).subtract(1, 1);
    tick(&mut engine)?;

    let calc = get_calc_mut(&mut engine, &calc_key);
    assert_eq!(calc.result, Some(0));
    Ok(())
}
