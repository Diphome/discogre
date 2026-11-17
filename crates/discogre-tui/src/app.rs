use discogre_core::Stage;

pub struct App {
    pub running: bool,
    pub stage: Stage,
}

impl App {
    pub fn new() -> Self {
        Self {
            running: true,
            stage: Stage::Detect,
        }
    }

    pub fn quit(&mut self) {
        self.running = false;
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}
