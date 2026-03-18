use crate::types::{Ballot, ProcessId, Value};

pub struct SynodState {
    pub id: ProcessId,
    pub total_nodes: usize,
    pub proposal: Option<Value>,
    pub ballot: Ballot,
    pub read_ballot: Ballot,
    pub impose_ballot: Ballot,
    pub estimate: Option<Value>,
    pub states: Vec<Option<(Option<Value>, Ballot)>>,
    pub ack_count: usize,
    pub decided: bool,
}

impl SynodState {
    pub fn new(id: ProcessId, total_nodes: usize) -> Self {
        Self {
            id,
            total_nodes,
            proposal: None,
            ballot: (id as i32) - (total_nodes as i32),
            read_ballot: 0,
            impose_ballot: (id as i32) - (total_nodes as i32),
            estimate: None,
            states: vec![None; total_nodes],
            ack_count: 0,
            decided: false,
        }
    }

    pub fn reset_for_proposal(&mut self, target_value: Value) {
        self.proposal = Some(target_value);
        self.ballot += self.total_nodes as Ballot;
        self.states = vec![None; self.total_nodes];
        self.ack_count = 0;
    }

    pub fn is_majority(&self, count: usize) -> bool {
        count > (self.total_nodes / 2)
    }

    pub fn count_gathered_states(&self) -> usize {
        self.states.iter().filter(|s| s.is_some()).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_initial_state_disjoint_ballots() {
        let total_nodes = 5;
        let state1 = SynodState::new(1, total_nodes);
        let state2 = SynodState::new(2, total_nodes);

        assert_eq!(state1.ballot, -4);
        assert_eq!(state2.ballot, -3);
        assert_eq!(state1.impose_ballot, -4);
    }

    #[test]
    fn test_reset_for_proposal_increments_ballot() {
        let mut state = SynodState::new(2, 5);
        let target_value = 1;

        state.reset_for_proposal(target_value);

        assert_eq!(state.proposal, Some(target_value));
        assert_eq!(state.ballot, 2);
        assert_eq!(state.ack_count, 0);
        assert_eq!(state.count_gathered_states(), 0);
    }

    #[test]
    fn test_majority_calculation() {
        let state = SynodState::new(0, 5);

        assert!(!state.is_majority(2));
        assert!(state.is_majority(3));
        assert!(state.is_majority(5));
    }
}
