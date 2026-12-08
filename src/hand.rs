use std::fmt::Display;

use crate::{
    card::CardMask,
    evaluator::{evaluate_from_mask, try_evaluate},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HandType {
    Single,
    Pair,
    Trips,
    Poker,
}

impl Display for HandType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HandType::Single => write!(f, "Single"),
            HandType::Pair => write!(f, "Pair"),
            HandType::Trips => write!(f, "Trips"),
            HandType::Poker => write!(f, "Poker"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Hand {
    pub cards: CardMask,
    pub hand_type: HandType,
    pub strength: i32,
}

impl Hand {
    pub fn try_from_cards(cards: CardMask) -> Option<Hand> {
        match cards.count() {
            0 | 4 => None,
            6.. => None,
            1 => Some(Hand {
                cards,
                hand_type: HandType::Single,
                strength: cards.0.trailing_zeros() as i32,
            }),
            2 => {
                let rank = cards.0.trailing_zeros() / 4;
                let rank_mask = 0xF << (rank * 4);

                if cards.0 & !rank_mask == 0 {
                    Some(Hand {
                        cards,
                        hand_type: HandType::Pair,
                        strength: 0x1000 + rank as i32,
                    })
                } else {
                    None
                }
            }
            3 => {
                let rank = cards.0.trailing_zeros() / 4;
                let rank_mask = 0xF << (rank * 4);

                if cards.0 & !rank_mask == 0 {
                    Some(Hand {
                        cards,
                        hand_type: HandType::Trips,
                        strength: 0x2000 + rank as i32,
                    })
                } else {
                    None
                }
            }
            5 => {
                // let rank = try_evaluate(cards);
                let rank = evaluate_from_mask(cards);
                // rank.and_then(|rank| {
                if rank.hand_type() < crate::evaluator::HandType::Straight {
                    return None;
                }

                Some(Hand {
                    cards,
                    hand_type: HandType::Poker,
                    strength: rank.into(),
                })
                // })
            }
        }
    }
}

impl Display for Hand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} (", self.cards)?;
        match self.hand_type {
            HandType::Single => write!(f, "Single")?,
            HandType::Pair => write!(f, "Pair")?,
            HandType::Trips => write!(f, "Trips")?,
            HandType::Poker => {
                write!(
                    f,
                    "Poker: {}",
                    match crate::evaluator::HandRank(self.strength).hand_type() {
                        crate::evaluator::HandType::Straight => "Straight",
                        crate::evaluator::HandType::Flush => "Flush",
                        crate::evaluator::HandType::FullHouse => "Full House",
                        crate::evaluator::HandType::FourOfAKind => "Four of a Kind",
                        crate::evaluator::HandType::StraightFlush => "Straight Flush",
                        _ => unreachable!(),
                    }
                )?;
            }
        }
        write!(f, ")")
    }
}
