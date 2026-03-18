use crate::messages::SynodMessage;
use crate::types::{ProcessId, Value};

pub trait NetworkInterface {
    fn broadcast(&mut self, msg: SynodMessage);
    fn send_to(&mut self, target: ProcessId, msg: SynodMessage);
}

pub trait TimerInterface {
    fn schedule_retry(&mut self);
}

pub trait OutputInterface {
    fn on_decide(&mut self, value: Value);
    fn on_abort(&mut self);
}
