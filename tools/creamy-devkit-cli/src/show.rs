use creamy_xmlc::SemanticModel;

use crate::{
    cli::{ShowCommand, StringOrNumber},
    compile_protocol,
    tui::{show_all_frames, show_memory_layout},
};

pub fn execute_show_cmd(show: ShowCommand) -> anyhow::Result<()> {
    match show {
        ShowCommand::Layout { flat, frame, file } => {
            let model = compile_protocol(&file)?;
            let frame_index = get_frame_index(&model, frame).unwrap();
            show_memory_layout(&model, flat, frame_index);
        }
        ShowCommand::Frames { file } => {
            let model = compile_protocol(&file)?;
            show_all_frames(&model);
        }
    }

    Ok(())
}

fn get_frame_index(model: &SemanticModel, key: StringOrNumber) -> Option<u8> {
    match key {
        StringOrNumber::String(name) => {
            let name_id = model.pool().try_get_id(&name)?;
            model
                .stable()
                .iter()
                .chain(model.extension())
                .chain(model.experimental())
                .find(|m| m.ident.value == name_id)
                .map(|m| m.kind)
        }
        StringOrNumber::Number(value) => Some(value),
    }
}
