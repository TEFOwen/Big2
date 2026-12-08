#![allow(dead_code, unused)]

mod agents;
mod card;
mod deck;
mod evaluator;
mod game;
mod game_runner;
mod hand;
mod moves;

use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::prelude::*;

use crate::agents::Agent;
use crate::card::CardMask;
use crate::deck::Deck;
use crate::game::GameState;
use crate::moves::Action;

#[pyclass(name = "Game")]
struct PyGame {
    state: GameState,
}

#[pymethods]
impl PyGame {
    #[new]
    fn new(deck_mask: u64, n_cards: u32) -> PyResult<Self> {
        if deck_mask >> 52 != 0 {
            return Err(PyValueError::new_err(
                "deck_mask must only use the lowest 52 bits",
            ));
        }

        let deck_mask = CardMask(deck_mask);

        if n_cards == 0 || n_cards > deck_mask.count() / 2 {
            return Err(PyValueError::new_err(format!(
                "n_cards must be between 1 and {}",
                deck_mask.count() / 2
            )));
        }

        let mut deck = Deck::from_mask(deck_mask);
        deck.shuffle();

        let mut hands = [CardMask(0); 2];
        for _ in 0..n_cards {
            hands[0] = hands[0] | deck.draw().unwrap().mask();
            hands[1] = hands[1] | deck.draw().unwrap().mask();
        }

        Ok(Self {
            state: game::game_state_with_hands(hands),
        })
    }

    fn snapshot(
        &self,
    ) -> (
        usize,
        Option<usize>,
        u64,
        u8,
        u64,
        Option<u64>,
        Option<u8>,
        Vec<Option<u64>>,
    ) {
        let player = self.state.current_player;
        let observation = game::observe(&self.state, player);

        let actions = game::legal_actions(&self.state)
            .into_iter()
            .map(|action| match action {
                Action::Pass => None,
                Action::Play(hand) => Some(hand.cards.0),
            })
            .collect();

        (
            player.index(),
            self.state.winner.map(|p| p.index()),
            observation.hand.0,
            observation.opponent_card_count,
            observation.played_cards.0,
            observation.current_hand.map(|h| h.cards.0),
            observation.required_card.map(|c| c.index()),
            actions,
        )
    }

    fn hands(&self) -> (u64, u64) {
        (self.state.hands[0].0, self.state.hands[1].0)
    }

    fn step(&mut self, action_index: usize) -> PyResult<()> {
        let actions = game::legal_actions(&self.state);

        let action = actions
            .get(action_index)
            .ok_or_else(|| PyIndexError::new_err("Invalid action index"))?;

        self.state = game::apply_action(&self.state, action)
            .map_err(|err| PyValueError::new_err(err.to_string()))?;

        Ok(())
    }

    #[pyo3(name = "clone")]
    fn clone_game(&self) -> Self {
        Self {
            state: self.state.clone(),
        }
    }
}

#[pyfunction]
fn legal_lead_masks(hand_mask: u64, required_card_index: Option<u8>) -> PyResult<Vec<u64>> {
    if hand_mask >> 52 != 0 {
        return Err(PyValueError::new_err(
            "hand_mask must only use the lowest 52 bits",
        ));
    }

    let required_card = match required_card_index {
        Some(index) if index < 52 => Some(card::Card::from_index(index)),
        Some(_) => {
            return Err(PyValueError::new_err(
                "required_card_index must be between 0 and 51",
            ));
        }
        None => None,
    };

    Ok(moves::generate_leads(CardMask(hand_mask), required_card)
        .into_iter()
        .map(|hand| hand.cards.0)
        .collect())
}

#[pyclass(name = "GreedyAgent")]
struct PyGreedyAgent {
    agent: crate::agents::GreedyAgent,
}

#[pymethods]
impl PyGreedyAgent {
    #[new]
    fn new() -> Self {
        Self {
            agent: crate::agents::GreedyAgent::new(),
        }
    }

    fn select_action(&mut self, game: PyRef<'_, PyGame>) -> PyResult<usize> {
        let state = &game.state;

        if state.winner.is_some() {
            return Err(PyValueError::new_err(
                "Cannot select an action at a terminal state",
            ));
        }

        let observation = crate::game::observe(state, state.current_player);
        let actions = crate::game::legal_actions(state);

        Ok(self.agent.select_action(&observation, &actions))
    }
}

#[pymodule]
fn big2(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(legal_lead_masks, m)?)?;
    m.add_class::<PyGame>()?;
    m.add_class::<PyGreedyAgent>()?;
    Ok(())
}
