mod watcher;

use std::{
    io::{ErrorKind, Read},
    path::PathBuf,
};

use creamy_engine_core::{InEvent, ModuleEvent, ModuleToken, TokenGenerator};
use rustc_hash::{FxHashMap, FxHashSet};
use smallvec::SmallVec;

use self::watcher::{FileEvent, FileEventKind, FileWatcher};
use super::{Loader, config::ValidLoaderConfig};

fn load_file(path: &PathBuf) -> Result<Box<[u8]>, std::io::Error> {
    log::info!("Loading package: {}", path.display());
    let mut file = std::fs::File::open(path)?;
    let mut buffer = Vec::new();
    file.read_to_end(&mut buffer)?;
    Ok(buffer.into_boxed_slice())
}

pub struct SyncLoader {
    watcher: FileWatcher,
    loaded: Vec<(Box<[u8]>, ModuleEvent)>,

    generator: TokenGenerator,
    tokens: FxHashMap<PathBuf, ModuleToken>,
    manual: FxHashSet<ModuleToken>,
}

impl SyncLoader {
    fn try_load_file(&mut self, path: PathBuf) -> Option<ModuleToken> {
        let Some(token) = self.generator.issue() else {
            log::error!("Cannot load module");
            return None;
        };

        match load_file(&path) {
            Ok(bytes) => {
                self.tokens.insert(path, token);
                self.loaded.push((
                    bytes,
                    ModuleEvent {
                        token,
                        event: InEvent::Load,
                    },
                ));
                Some(token)
            }
            Err(error) => {
                log::error!("{error}");
                self.generator.recycle(token);
                None
            }
        }
    }
    /// Creates a new [`Loader`]
    ///
    /// # Errors
    ///
    /// This function will return an error if the underlying inotify instance fails to initialize.
    pub fn new(config: ValidLoaderConfig) -> Result<Self, std::io::Error> {
        let (watcher, found) = FileWatcher::new(config.plugin_directory)?;
        let mut tokens = FxHashMap::default();
        let mut generator = TokenGenerator::default();
        let mut loaded = Vec::new();
        for path in found {
            match load_file(&path) {
                Ok(package) => {
                    let Some(token) = generator.issue() else {
                        log::error!("Cannot load module");
                        break;
                    };

                    tokens.insert(path, token);
                    loaded.push((
                        package,
                        ModuleEvent {
                            token,
                            event: InEvent::Load,
                        },
                    ));
                }
                Err(e) => {
                    log::error!("y:{e}");
                }
            }
        }
        Ok(Self {
            watcher,
            loaded,
            generator,
            tokens,
            manual: FxHashSet::default(),
        })
    }

    pub fn load_manually(&mut self, package: Box<[u8]>) {
        let Some(token) = self.generator.issue() else {
            log::error!("Cannot load module");
            return;
        };

        self.loaded.push((
            package,
            ModuleEvent {
                token,
                event: InEvent::Load,
            },
        ));

        self.manual.insert(token);
    }
}

const fn file_event_to_in_event(event: FileEventKind) -> InEvent {
    match event {
        FileEventKind::Moved | FileEventKind::Changed => InEvent::Reload,
    }
}

impl Loader for SyncLoader {
    fn tick(&mut self) {
        match self.watcher.try_read_events() {
            Ok(iter) => {
                let events = iter.collect::<SmallVec<[_; 4]>>();
                for FileEvent { path, kind } in events {
                    let token = if let Some(token) = self.tokens.get(&path) {
                        *token
                    } else {
                        let Some(token) = self.try_load_file(path) else {
                            continue;
                        };

                        token
                    };

                    self.loaded.push((
                        Box::default(),
                        ModuleEvent {
                            token,
                            event: file_event_to_in_event(kind),
                        },
                    ));
                }
            }
            Err(error) => {
                if error.kind() != ErrorKind::WouldBlock {
                    log::error!("{error}");
                }
            }
        }
    }

    fn take_loaded_package(&mut self) -> Option<(Box<[u8]>, ModuleEvent)> {
        self.loaded.pop()
    }
}
