use framebus::{
    define_bus,
    permissions::{ProtocolConsumer, ProtocolDirection, ProvidedProtocol},
};
use framebus_core::{
    ProtocolId, Subscriber, SubscriberId, UntypedMessage, impl_typed_message,
    message::cast_message, subscribers,
};

define_bus! {
    max_messages: 1024,
    max_protocols: 32,
    max_subscribers: 32,
}

impl_typed_message!(SecretMessage {
    /* padding: [u8; 4] */
    password: u64,
    /* padding: [u8; 16] */
});

#[derive(Debug)]
struct Journal {
    inc: IncBuf,
    _out: OutBuf,
}
impl Journal {
    fn new(inc: IncBuf, out: OutBuf) -> Self {
        Self { inc, _out: out }
    }
}

impl Subscriber for Journal {
    fn notify(&mut self) {
        while let Some(message) = self.inc.pop() {
            if message.kind != 42 {
                continue;
            }
            let secret: SecretMessage = cast_message(message);
            println!("Secret password from {} is {}", secret.src, secret.password);
        }
    }
}

#[derive(Debug)]
struct Daemon {
    inc: IncBuf,
    out: OutBuf,
}

impl Daemon {
    fn new(inc: IncBuf, out: OutBuf) -> Self {
        Self { inc, out }
    }
}

const ONE: SubscriberId = SubscriberId::new_u8(1).unwrap();

impl Subscriber for Daemon {
    fn notify(&mut self) {
        assert_eq!(self.inc.count(), 0);
        self.out.send(SecretMessage {
            dst: SubscriberId::new_u8(2).unwrap(),
            protocol: ProtocolId::new_u8(1).unwrap(),
            src: ONE,
            kind: 42,
            password: 0xdead_beef,
        });
    }
}

#[derive(Debug)]
pub struct Malware {
    inc: IncBuf,
    out: OutBuf,
    decrypted_passwords: Vec<u64>,
}

impl Malware {
    fn new(inc: IncBuf, out: OutBuf) -> Self {
        Self {
            inc,
            out,
            decrypted_passwords: vec![],
        }
    }

    fn spam(&mut self) {
        self.out.send_many_iter_exact(core::iter::repeat_n(
            UntypedMessage {
                dst: 1,
                protocol: 1,
                src: 0,
                kind: 42,
                payload: [0x7e; 28],
            },
            100,
        ));
    }
}

impl Subscriber for Malware {
    fn notify(&mut self) {
        while let Some(message) = self.inc.pop() {
            if message.kind != 42 {
                continue;
            }
            let secret: SecretMessage = cast_message(message);
            println!(
                "Secret password from {} is ox{:x}",
                secret.src, secret.password
            );
            self.decrypted_passwords.push(secret.password);
        }
    }
}

subscribers! {
    Service,
    Daemon => Daemon,
    Journal => Journal,
    Malware => Malware,
}

impl Service {
    fn as_malware_mut(&mut self) -> &mut Malware {
        match self {
            Service::Daemon(_) | Service::Journal(_) => unreachable!(),
            Service::Malware(s) => s,
        }
    }
}

const ONEP: ProtocolId = ProtocolId::new_u8(1).unwrap();

#[test]
fn spoof_subscriber_and_spam() -> Result<(), Box<dyn core::error::Error>> {
    let mut bus = MessageBus::<Service>::new();
    let daemon_id = bus.add_subscriber(Daemon::new)?;
    let journal_id = bus.add_subscriber(Journal::new)?;

    let permissions = bus.permissions();
    let protocol = permissions
        .create_protocol(ProvidedProtocol {
            provider: journal_id,
            local_protocol: ONEP,
            direction: ProtocolDirection::ConsumerToProvider,
        })
        .unwrap();

    permissions.create_permission(
        &protocol,
        ProtocolConsumer {
            consumer: daemon_id,
            local_protocol: ONEP,
        },
    );

    bus.tick();
    bus.tick();

    bus.remove_subscriber(journal_id)?;
    let malware_id = bus.add_subscriber(Malware::new)?;
    assert_eq!(journal_id, malware_id);

    bus.tick();

    let malware = bus.get_subscriber_mut(malware_id).unwrap().as_malware_mut();
    assert_ne!(&malware.decrypted_passwords, &[0xdead_beef]);

    malware.spam();

    bus.tick();
    bus.tick();

    Ok(())
}
