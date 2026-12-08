#![allow(dead_code)]

use std::{
    fmt::{Debug, Display},
    fs::File,
    io::{BufReader, Read},
    write,
};

use once_cell::sync::Lazy;

use crate::card::CardMask;

// const HAND_RANKS_FILE_NAME: &str = "handranks.dat";

// pub static HAND_RANKS: Lazy<Box<[i32]>> = Lazy::new(|| {
//     let mut hand_ranks = vec![0; 32487834];
//     let file = File::open(HAND_RANKS_FILE_NAME)
//         .expect(&format!("Could not open {}", HAND_RANKS_FILE_NAME));
//     let mut reader = BufReader::new(file);
//     let mut buffer = [0; std::mem::size_of::<i32>()];
//     for i in 0..hand_ranks.len() {
//         reader
//             .read_exact(&mut buffer)
//             .expect(&format!("Could not read from {}", HAND_RANKS_FILE_NAME));
//         hand_ranks[i] = i32::from_le_bytes(buffer);
//     }
//     hand_ranks.into_boxed_slice()
// });

const HAND_RANKS_COUNT: usize = 32_487_834;

static HAND_RANKS_DATA: &[u8; HAND_RANKS_COUNT * 4] = include_bytes!("../handranks.dat");

pub static HAND_RANKS: Lazy<Box<[i32]>> = Lazy::new(|| {
    HAND_RANKS_DATA
        .chunks_exact(4)
        .map(|bytes| i32::from_le_bytes(bytes.try_into().unwrap()))
        .collect::<Vec<_>>()
        .into_boxed_slice()
});

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct HandRank(pub i32);

impl From<HandRank> for i32 {
    fn from(rank: HandRank) -> Self {
        rank.0
    }
}

impl Display for HandRank {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "0x{:X}", self.0)
    }
}

impl HandRank {
    pub fn hand_type(&self) -> HandType {
        (self.0 >> 12).into()
    }
}

impl Debug for HandRank {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{:?} ({})", self.hand_type(), self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HandType {
    HighCard = 1,
    OnePair,
    TwoPair,
    ThreeOfAKind,
    Straight,
    Flush,
    FullHouse,
    FourOfAKind,
    StraightFlush,
}

impl From<i32> for HandType {
    fn from(value: i32) -> Self {
        match value {
            1 => HandType::HighCard,
            2 => HandType::OnePair,
            3 => HandType::TwoPair,
            4 => HandType::ThreeOfAKind,
            5 => HandType::Straight,
            6 => HandType::Flush,
            7 => HandType::FullHouse,
            8 => HandType::FourOfAKind,
            9 => HandType::StraightFlush,
            _ => panic!("Invalid hand type"),
        }
    }
}

impl Display for HandType {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match self {
                HandType::HighCard => "High Card",
                HandType::OnePair => "One Pair",
                HandType::TwoPair => "Two Pair",
                HandType::ThreeOfAKind => "Three of a Kind",
                HandType::Straight => "Straight",
                HandType::Flush => "Flush",
                HandType::FullHouse => "Full House",
                HandType::FourOfAKind => "Four of a Kind",
                HandType::StraightFlush => "Straight Flush",
            }
        )
    }
}

#[inline(always)]
pub fn evaluate(cards: CardMask) -> HandRank {
    let cards = cards.twos_low();
    debug_assert!(
        [5, 6, 7].contains(&cards.count()),
        "Invalid number of cards (must be 5, 6, or 7)"
    );
    let iter = (1..=52).filter(|&i| cards.0 & (1 << (i - 1)) > 0);
    evaluate_iter(iter)
}

pub fn try_evaluate(cards: CardMask) -> Option<HandRank> {
    let cards = cards.twos_low();
    if ![5, 6, 7].contains(&cards.count()) {
        return None;
    }
    let iter = (1..=52).filter(|&i| cards.0 & (1 << (i - 1)) > 0);
    try_evaluate_iter(iter)
}

pub fn evaluate_from_mask(cards: CardMask) -> HandRank {
    let cards = cards.twos_low();
    debug_assert!(cards.count() == 5, "Invalid number of cards (must be 5)");
    let mut rank = HAND_RANKS[54 + cards.0.trailing_zeros() as usize];
    let mut remaining = cards.remove_mask(CardMask(1 << cards.0.trailing_zeros()));
    while !remaining.is_empty() {
        rank = HAND_RANKS[(rank + remaining.0.trailing_zeros() as i32 + 1) as usize];
        remaining = remaining.remove_mask(CardMask(1 << remaining.0.trailing_zeros()));
    }
    HandRank(HAND_RANKS[rank as usize])
}

pub fn try_evaluate_iter(cards: impl IntoIterator<Item = i32>) -> Option<HandRank> {
    let mut iter = cards.into_iter();
    let mut rank = HAND_RANKS[53 + iter.next()? as usize];
    rank = HAND_RANKS[(rank + iter.next()?) as usize];
    rank = HAND_RANKS[(rank + iter.next()?) as usize];
    rank = HAND_RANKS[(rank + iter.next()?) as usize];
    rank = HAND_RANKS[(rank + iter.next()?) as usize];
    if let Some(card) = iter.next() {
        rank = HAND_RANKS[(rank + card) as usize];
        if let Some(card) = iter.next() {
            Some(HandRank(HAND_RANKS[(rank + card) as usize]))
        } else {
            Some(HandRank(HAND_RANKS[rank as usize]))
        }
    } else {
        Some(HandRank(HAND_RANKS[rank as usize]))
    }
}

#[inline(always)]
pub fn evaluate_iter(cards: impl IntoIterator<Item = i32>) -> HandRank {
    let mut iter = cards.into_iter();
    let mut rank = HAND_RANKS[53 + iter.next().unwrap() as usize];
    rank = HAND_RANKS[(rank + iter.next().unwrap()) as usize];
    rank = HAND_RANKS[(rank + iter.next().unwrap()) as usize];
    rank = HAND_RANKS[(rank + iter.next().unwrap()) as usize];
    rank = HAND_RANKS[(rank + iter.next().unwrap()) as usize];
    if let Some(card) = iter.next() {
        rank = HAND_RANKS[(rank + card) as usize];
        if let Some(card) = iter.next() {
            HandRank(HAND_RANKS[(rank + card) as usize])
        } else {
            HandRank(HAND_RANKS[rank as usize])
        }
    } else {
        HandRank(HAND_RANKS[rank as usize])
    }
}

#[cfg(test)]
mod tests {
    use crate::card::{Card, Rank, Suit};

    use super::*;

    #[test]
    fn test_hand_rank() {
        let hand_rank = evaluate(
            Card::new(Rank::Two, Suit::Spades).mask()
                | Card::new(Rank::Two, Suit::Hearts).mask()
                | Card::new(Rank::Two, Suit::Diamonds).mask()
                | Card::new(Rank::Two, Suit::Clubs).mask()
                | Card::new(Rank::Three, Suit::Spades).mask(),
        );
        assert!(hand_rank.hand_type() == HandType::FourOfAKind);

        let hand_rank = evaluate(
            Card::new(Rank::Ace, Suit::Spades).mask()
                | Card::new(Rank::Ten, Suit::Spades).mask()
                | Card::new(Rank::Two, Suit::Spades).mask()
                | Card::new(Rank::Three, Suit::Spades).mask()
                | Card::new(Rank::King, Suit::Hearts).mask()
                | Card::new(Rank::Four, Suit::Spades).mask()
                | Card::new(Rank::Five, Suit::Spades).mask(),
        );
        assert!(
            hand_rank.0 == 0x9001,
            "Expected 0x9001, got 0x{:X}",
            hand_rank.0
        );
    }
}
