use crate::{
    card::{Card, CardMask},
    hand::Hand,
    moves::{Action, generate_leads, generate_responses},
};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Player {
    Player1,
    Player2,
}

impl Player {
    pub fn next(self) -> Player {
        match self {
            Player::Player1 => Player::Player2,
            Player::Player2 => Player::Player1,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Player::Player1 => 0,
            Player::Player2 => 1,
        }
    }
}

#[derive(Clone)]
pub struct GameState {
    pub hands: [CardMask; 2],
    pub current_player: Player,
    pub current_hand: Option<Hand>,
    pub required_card: Option<Card>,
    pub played_cards: CardMask,
    pub winner: Option<Player>,
}

pub fn game_state_with_hands(hands: [CardMask; 2]) -> GameState {
    let mut player = Player::Player1;
    let mut required_card = None;
    for i in 0..52 {
        let card = CardMask(1 << i);
        if hands[0].contains_mask(card) {
            required_card = Some(Card::from_mask(card));
            break;
        }
        if hands[1].contains_mask(card) {
            required_card = Some(Card::from_mask(card));
            player = Player::Player2;
            break;
        }
    }

    debug_assert!(required_card.is_some());

    GameState {
        hands: hands,
        current_player: player,
        current_hand: None,
        required_card: required_card,
        played_cards: CardMask(0),
        winner: None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Observation {
    pub hand: CardMask,
    pub opponent_card_count: u8,
    pub played_cards: CardMask,
    pub current_hand: Option<Hand>,
    pub required_card: Option<Card>,
}

pub fn legal_actions(state: &GameState) -> Vec<Action> {
    if state.winner.is_some() {
        return Vec::new();
    }

    let hand = state.hands[state.current_player.index()];

    let actions = match state.current_hand {
        None => generate_leads(hand, state.required_card)
            .into_iter()
            .map(Action::Play)
            .collect(),
        Some(current_hand) => {
            let mut actions = vec![Action::Pass];
            actions.extend(
                generate_responses(hand, current_hand)
                    .into_iter()
                    .map(Action::Play),
            );
            actions
        }
    };

    debug_assert!(
        state.required_card.is_none()
            || actions.iter().all(|action| match action {
                Action::Pass => true,
                Action::Play(hand) => hand.cards.contains(state.required_card.unwrap()),
            })
    );

    debug_assert!(
        state.current_hand.is_none()
            || actions.iter().all(|action| match action {
                Action::Pass => true,
                Action::Play(hand) =>
                    hand.strength > state.current_hand.unwrap().strength
                        && hand.hand_type == state.current_hand.unwrap().hand_type,
            })
    );

    actions
}

#[derive(Debug, Error)]
pub enum GameError {
    #[error("Passing when no current hand is present")]
    PassingWithoutCurrentHand,
    #[error("Playing a hand that is not in the player's hand")]
    PlayingInvalidHand,
    #[error("Playing a hand weaker or equal to the current hand")]
    PlayingNonBetterHand,
    #[error("Playing a hand of a different type than the current hand")]
    PlayingDifferentTypeHand,
    #[error("Playing a hand that does not contain the required card")]
    PlayingWithoutRequiredCard,
    #[error("Game already finished")]
    GameAlreadyFinished,
}

pub fn apply_action(state: &GameState, action: &Action) -> Result<GameState, GameError> {
    if state.winner.is_some() {
        return Err(GameError::GameAlreadyFinished);
    }

    let mut state = (*state).clone();

    match action {
        Action::Pass => {
            if state.current_hand.is_none() {
                return Err(GameError::PassingWithoutCurrentHand);
            }
            state.current_player = state.current_player.next();
            state.current_hand = None;
        }
        Action::Play(hand) => {
            debug_assert!(*hand == Hand::try_from_cards(hand.cards).unwrap());

            if !state.hands[state.current_player.index()].contains_mask(hand.cards) {
                return Err(GameError::PlayingInvalidHand);
            }

            if let Some(required_card) = state.required_card {
                if !hand.cards.contains(required_card) {
                    return Err(GameError::PlayingWithoutRequiredCard);
                }
            }

            if let Some(current_hand) = state.current_hand {
                if hand.strength <= current_hand.strength {
                    return Err(GameError::PlayingNonBetterHand);
                }
                if hand.hand_type != current_hand.hand_type {
                    return Err(GameError::PlayingDifferentTypeHand);
                }
            }

            state.hands[state.current_player.index()] =
                state.hands[state.current_player.index()].remove_mask(hand.cards);
            state.played_cards = state.played_cards | hand.cards;
            state.current_hand = Some(hand.clone());
            state.required_card = None;
            if state.hands[state.current_player.index()].is_empty() {
                state.winner = Some(state.current_player);
            }
            state.current_player = state.current_player.next();
        }
    }

    Ok(state)
}

pub fn observe(state: &GameState, player: Player) -> Observation {
    Observation {
        hand: state.hands[player.index()],
        opponent_card_count: state.hands[player.next().index()].count() as u8,
        played_cards: state.played_cards,
        current_hand: state.current_hand,
        required_card: state.required_card,
    }
}
