use framebus::{
    define_bus,
    permissions::{ConsumeRequest, ProtocolDirection, ProvidedProtocol},
};
use framebus_core::{
    ProtocolId, Subscriber, SubscriberId, UntypedFrame, frame::cast_frame, impl_named_key,
    impl_typed_frame, subscribers,
};

define_bus! {
    max_frames: 1024,
    max_protocols: 32,
    max_subscribers: 32,
}

impl_typed_frame!(SecretData {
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
        while let Some(frame) = self.inc.pop() {
            if frame.kind != 42 {
                continue;
            }
            let secret: SecretData = cast_frame(frame);
            println!(
                "Secret password from {} is {}",
                secret.sender, secret.password
            );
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
        self.out.send(SecretData {
            destination: SubscriberId::new_u8(2).unwrap(),
            protocol: ProtocolId::new_u8(1).unwrap(),
            sender: ONE,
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
            UntypedFrame {
                destination: 1,
                protocol: 1,
                sender: 0,
                kind: 42,
                payload: [0x7e; 28],
            },
            100,
        ));
    }
}

impl Subscriber for Malware {
    fn notify(&mut self) {
        while let Some(frame) = self.inc.pop() {
            if frame.kind != 42 {
                continue;
            }
            let secret: SecretData = cast_frame(frame);
            println!(
                "Secret password from {} is ox{:x}",
                secret.sender, secret.password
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

impl_named_key!(Self for Daemon => Service::Daemon);
impl_named_key!(Self for Journal => Service::Journal);
impl_named_key!(Self for Malware => Service::Malware);

const ONEP: ProtocolId = ProtocolId::new_u8(1).unwrap();

#[test]
fn spoof_subscriber_and_spam() -> Result<(), Box<dyn core::error::Error>> {
    let mut bus = FrameBus::<Service>::new();
    let daemon_key = bus.add_named_subscriber::<Daemon>(Daemon::new)?;
    let journal_key = bus.add_named_subscriber::<Journal>(Journal::new)?;

    let permissions = bus.permissions();
    let protocol = permissions
        .create_protocol(ProvidedProtocol {
            provider: journal_key.id(),
            local_protocol: ONEP,
            direction: ProtocolDirection::ConsumerToProvider,
        })
        .unwrap();

    let _ = permissions.set_permission(
        &protocol,
        ConsumeRequest {
            consumer: daemon_key.id(),
            local_protocol: ONEP,
        },
    );

    bus.tick();
    bus.tick();

    let journal_id = journal_key.id();
    bus.remove_subscriber(journal_key)?;
    let malware_key = bus.add_named_subscriber::<Malware>(Malware::new)?;
    assert_eq!(journal_id, malware_key.id());

    bus.tick();

    let malware = bus.get_named_subscriber_mut(&malware_key);
    assert_ne!(&malware.decrypted_passwords, &[0xdead_beef]);

    malware.spam();

    bus.tick();
    bus.tick();

    Ok(())
}
