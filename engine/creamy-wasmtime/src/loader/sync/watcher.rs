use std::path::{Path, PathBuf};

use creamy_engine_core::PACKAGE_FILE_EXTENSION;
use inotify::{EventMask, Events, Inotify, WatchDescriptor, WatchMask};

#[derive(Clone, Copy)]
pub enum FileEventKind {
    Moved,
    Changed,
}

pub struct FileEvent {
    pub path: PathBuf,
    pub kind: FileEventKind,
}

pub struct FileIterator<'a> {
    directory: PathBuf,
    iter: Events<'a>,
}

impl Iterator for FileIterator<'_> {
    type Item = FileEvent;

    fn next(&mut self) -> Option<Self::Item> {
        let event = self.iter.next()?;

        let kind = match event.mask {
            //EventMask::DELETE | EventMask::MOVED_FROM => return None,
            EventMask::CLOSE_WRITE => FileEventKind::Changed,
            EventMask::MOVED_TO => FileEventKind::Moved,
            _ => return None,
        };

        let name = event.name?;
        let path = self.directory.join(name);
        let extension = path.extension()?;

        let is_valid_ext = extension == PACKAGE_FILE_EXTENSION;

        let is_valid = is_valid_ext
            && match std::fs::metadata(&path) {
                Ok(metadata) => metadata.is_file(),
                Err(error) => {
                    log::error!("{error}");
                    false
                }
            };

        if !is_valid {
            return None;
        }

        Some(FileEvent { path, kind })
    }
}

pub struct FileWatcher {
    _descriptor: WatchDescriptor,
    directory: PathBuf,
    inotify: Inotify,
    buffer: Vec<u8>,
}

fn is_valid_plugin_file(path: &Path) -> bool {
    let Some(extension) = path.extension() else {
        return false;
    };

    if extension != PACKAGE_FILE_EXTENSION {
        return false;
    }

    match std::fs::metadata(path) {
        Ok(metadata) => metadata.is_file(),
        Err(error) => {
            log::error!("{error}");
            false
        }
    }
}

impl FileWatcher {
    pub fn new(directory: impl AsRef<Path>) -> Result<(Self, Vec<PathBuf>), std::io::Error> {
        let directory = directory.as_ref();
        let inotify = Inotify::init()?;
        let descriptor = inotify.watches().add(
            directory,
            WatchMask::DELETE | WatchMask::CLOSE_WRITE | WatchMask::MOVE,
        )?;

        let mut existing_files = Vec::new();
        if let Ok(entries) = std::fs::read_dir(directory) {
            for entry in entries.flatten() {
                let path = entry.path();
                if is_valid_plugin_file(&path) {
                    existing_files.push(path);
                }
            }
        }

        Ok((
            Self {
                _descriptor: descriptor,
                directory: directory.into(),
                inotify,
                buffer: vec![0u8; 4096],
            },
            existing_files,
        ))
    }

    pub fn try_read_events(&mut self) -> Result<FileIterator<'_>, std::io::Error> {
        Ok(FileIterator {
            directory: self.directory.clone(),
            iter: self.inotify.read_events(&mut self.buffer)?,
        })
    }
}
