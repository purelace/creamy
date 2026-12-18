#[derive(Default)]
pub struct CMPGeneratorBuilder {
    frames: usize,
    fields_per_frame: usize,
}

impl CMPGeneratorBuilder {
    #[must_use]
    pub const fn frames(mut self, val: usize) -> Self {
        self.frames = val;
        self
    }

    #[must_use]
    pub const fn fields_per_frame(mut self, val: usize) -> Self {
        self.fields_per_frame = val;
        self
    }

    #[must_use]
    pub const fn build(self) -> Generator {
        Generator {
            config: self,
            frames_created: 0,
            child_created: 0,
            state: State::OpenFrame,
        }
    }
}

pub struct Generator {
    config: CMPGeneratorBuilder,
    frames_created: usize,
    child_created: usize,
    state: State,
}

enum State {
    OpenFrame,
    FrameFields,
    CloseFrame,
}

impl Iterator for Generator {
    type Item = String;

    fn next(&mut self) -> Option<Self::Item> {
        if self.frames_created >= self.config.frames {
            return None;
        }

        match self.state {
            // --- FRAMES ---
            State::OpenFrame => {
                let limit = self.config.frames;
                if self.frames_created < limit {
                    self.child_created = 0;
                    self.state = State::FrameFields;
                    Some(format!(
                        "dup Frame{value} {{\n",
                        value = self.frames_created,
                    ))
                } else {
                    self.state = State::CloseFrame;
                    self.next()
                }
            }
            State::FrameFields => {
                if self.child_created < self.config.fields_per_frame {
                    let res = format!("f{}: u8,", self.child_created);
                    self.child_created += 1;
                    Some(res)
                } else {
                    self.state = State::CloseFrame;
                    self.next()
                }
            }
            State::CloseFrame => {
                self.frames_created += 1;
                self.state = State::OpenFrame;
                Some("\n}".to_string())
            }
        }
    }
}
