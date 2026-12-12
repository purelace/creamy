#[allow(clippy::struct_excessive_bools)]
pub struct Args {
    pub eq: bool,
    pub ord: bool,
    pub hash: bool,
    pub creamy_sdk_path: &'static str,
    pub engine_core_path: &'static str,
    pub module_name: String,
}

impl Args {
    pub(crate) fn typed_message_trait_path(&self) -> String {
        format!("{}::message::TypedMessage", self.creamy_sdk_path)
    }

    pub(crate) fn untyped_message_path(&self) -> String {
        format!("{}::message::UntypedMessage", self.creamy_sdk_path)
    }

    pub(crate) fn message_trait_path(&self) -> String {
        format!("{}::message::Message", self.creamy_sdk_path)
    }

    pub(crate) fn message_size_path(&self) -> String {
        format!("{}::defines::MESSAGE_SIZE", self.creamy_sdk_path)
    }

    pub(crate) fn cast_message_fn_path(&self) -> String {
        format!("{}::message::cast_message", self.creamy_sdk_path)
    }

    pub(crate) fn dispatch_delegate_trait_path(&self) -> String {
        format!("{}::api::DispatchDelegate", self.creamy_sdk_path)
    }

    pub(crate) fn stream_message_trait_path(&self) -> String {
        format!("{}::stream::StreamMessage", self.creamy_sdk_path)
    }

    pub(crate) fn atomic_message_trait_path(&self) -> String {
        format!("{}::message::AtomicMessage", self.creamy_sdk_path)
    }

    pub(crate) fn atomic_impl_path(&self) -> String {
        format!("{}::message::Atomic", self.creamy_sdk_path)
    }

    pub(crate) fn stream_impl_path(&self) -> String {
        format!("{}::message::Stream", self.creamy_sdk_path)
    }

    pub(crate) fn array_path(&self) -> String {
        format!("{}::stream::Array", self.creamy_sdk_path)
    }

    pub(crate) fn binary_read_derive_path(&self) -> String {
        format!("{}::binary::BinRead", self.creamy_sdk_path)
    }

    pub(crate) fn binary_write_derive_path(&self) -> String {
        format!("{}::binary::BinWrite", self.creamy_sdk_path)
    }

    pub(crate) fn subscriber_id_path(&self) -> String {
        format!("{}::SubscriberId", self.creamy_sdk_path)
    }

    pub(crate) fn protocol_id_path(&self) -> String {
        format!("{}::ProtocolId", self.creamy_sdk_path)
    }

    pub(crate) fn stream_pool_path(&self) -> String {
        format!("{}::stream::StreamPool", self.creamy_sdk_path)
    }

    pub(crate) fn message_metadata_path(&self) -> String {
        format!("{}::message::Metadata", self.creamy_sdk_path)
    }

    pub(crate) fn stream_reader_error_path(&self) -> String {
        format!("{}::stream::ReaderError", self.creamy_sdk_path)
    }

    pub(crate) fn api_scanner_trait_path(&self) -> String {
        format!("{}::scanner::ApiScanner", self.engine_core_path)
    }

    pub(crate) fn protocol_api_path(&self) -> String {
        format!("{}::scanner::ProtocolApi", self.engine_core_path)
    }

    pub(crate) fn access_path(&self) -> String {
        format!("{}::scanner::Access", self.engine_core_path)
    }

    pub(crate) fn package_path(&self) -> String {
        format!("{}::manifest::Package", self.engine_core_path)
    }

    pub(crate) fn version_path(&self) -> String {
        format!("{}::manifest::Version", self.engine_core_path)
    }
}
