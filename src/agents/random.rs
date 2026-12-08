use rand::RngExt;

use crate::agents::Agent;

pub struct RandomAgent;

impl Agent for RandomAgent {
    fn select_action(
        &mut self,
        _observation: &crate::game::Observation,
        legal_actions: &[crate::moves::Action],
    ) -> usize {
        rand::rng().random_range(0..legal_actions.len())
    }
}
