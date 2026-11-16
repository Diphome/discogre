use discogre_core::PipelineStage;

pub struct App {
    pub running: bool,
    pub stage: PipelineStage,
}

impl App {
    pub fn new() -> Self {
        Self {
            running: true,
            stage: PipelineStage::Idle,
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
