use crate::{game::Observation, moves::Action};

pub mod cfr;
pub mod greedy;
pub mod human;
pub mod random;

pub use cfr::CfrAgent;
pub use greedy::GreedyAgent;
pub use human::HumanAgent;
pub use random::RandomAgent;

pub fn choose(n: usize, k: usize) -> usize {
    if k == 0 {
        1
    } else if n % k == 0 {
        (n / k) * choose(n - 1, k - 1)
    } else {
        n * choose(n - 1, k - 1) / k
    }
}

pub trait Agent {
    /// Selects an action based on the given observation and legal actions.
    ///
    /// Arguments:
    /// * `observation` - The current game state as seen by the agent.
    /// * `legal_actions` - A slice of legal actions that the agent can take.
    ///
    /// Returns:
    /// The index of the selected action in the `legal_actions` slice.
    fn select_action(&mut self, observation: &Observation, legal_actions: &[Action]) -> usize;

    fn reset(&mut self) {
        // Default implementation does nothing.
    }
}
