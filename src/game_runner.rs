use std::str::SplitWhitespace;

use rand::random;
use thiserror::Error;

use crate::{
    agents::Agent,
    card::{Card, CardMask},
    deck::Deck,
    game::{GameState, Player, apply_action, game_state_with_hands, legal_actions, observe},
};

pub fn random_game_state(deck: CardMask, n_cards: u32) -> GameState {
    assert!(
        n_cards > 0 && n_cards <= deck.count() / 2,
        "Number of cards must be between 1 and {}",
        deck.count() / 2
    );

    let mut deck = Deck::from_mask(deck);
    deck.shuffle();
    let mut hands = [CardMask(0); 2];
    for _ in 0..n_cards {
        hands[0] = hands[0] | deck.draw().unwrap().mask();
        hands[1] = hands[1] | deck.draw().unwrap().mask();
    }

    game_state_with_hands(hands)
}

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error("Invalid action selected by agent")]
    InvalidAction,
    #[error("Game error: {0}")]
    GameError(#[from] crate::game::GameError),
}

pub fn game_step(
    state: &GameState,
    agents: &mut [Box<dyn Agent>; 2],
) -> Result<GameState, RuntimeError> {
    let observation = observe(state, state.current_player);
    let legal_actions = legal_actions(state);
    let action = agents[state.current_player.index()].select_action(&observation, &legal_actions);

    if action >= legal_actions.len() {
        return Err(RuntimeError::InvalidAction);
    }

    let action = &legal_actions[action];
    let new_state = apply_action(state, action)?;

    Ok(new_state)
}

pub fn run_game(
    mut state: GameState,
    agents: &mut [Box<dyn Agent>; 2],
) -> Result<(GameState, usize), RuntimeError> {
    agents.iter_mut().for_each(|agent| agent.reset());

    let mut steps = 0;
    while state.winner.is_none() {
        state = game_step(&state, agents)?;
        steps += 1;
    }
    Ok((state, steps))
}
