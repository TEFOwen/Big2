use std::fmt::Display;

use crate::{
    card::{Card, CardMask},
    game::GameState,
    hand::Hand,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Action {
    Play(Hand),
    Pass,
}

impl Display for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Action::Play(hand) => write!(f, "Play {}", hand),
            Action::Pass => write!(f, "Pass"),
        }
    }
}

fn generate_singles(hand: CardMask, required_card: Option<Card>) -> Vec<Hand> {
    if let Some(card) = required_card {
        if !hand.contains(card) {
            return Vec::new();
        } else {
            return vec![Hand::try_from_cards(card.mask()).unwrap()];
        }
    }

    let mut results = Vec::new();
    for i in 0..52u64 {
        if hand.0 & (1 << i) != 0 {
            results.push(Hand::try_from_cards(CardMask(1 << i)).unwrap());
        }
    }

    results
}

fn generate_n_of_a_kind(hand: CardMask, n: u32, required_card: Option<Card>) -> Vec<Hand> {
    let mut results = Vec::new();

    for rank in 0..13 {
        let group = (hand.0 >> (rank * 4)) & 0xF;
        if group.count_ones() < n {
            continue;
        }

        let mut subset = group;

        while subset != 0 {
            if subset.count_ones() == n {
                let cards = CardMask(subset << (rank * 4));
                if required_card.is_none() || cards.contains(required_card.unwrap()) {
                    results.push(Hand::try_from_cards(cards).unwrap());
                }
            }

            subset = (subset - 1) & group;
        }
    }

    results
}

fn generate_combinations(
    cards: &[u8],
    start: usize,
    remaining: usize,
    mask: u64,
    result: &mut Vec<CardMask>,
) {
    if remaining == 0 {
        result.push(CardMask(mask));
        return;
    }

    if start + remaining > cards.len() {
        return;
    }

    for i in start..=cards.len() - remaining {
        generate_combinations(cards, i + 1, remaining - 1, mask | (1 << cards[i]), result);
    }
}

const FLUSH_MASK: u64 = 0x1111111111111;

fn generate_subsets(group: u64, n: u32) -> Vec<u64> {
    let mut results = Vec::new();
    let mut subset = group;

    while subset != 0 {
        if subset.count_ones() == n {
            results.push(subset);
        }

        subset = (subset - 1) & group;
    }

    results
}

fn generate_flushes(hand: CardMask, results: &mut Vec<Hand>) {
    for i in 0..4 {
        let mask = FLUSH_MASK << i;
        let flush = hand.0 & mask;
        if flush.count_ones() >= 5 {
            let mut indices: Vec<u8> = Vec::with_capacity(13);
            let mut remaining = flush;

            while remaining != 0 {
                indices.push(remaining.trailing_zeros() as u8);
                remaining &= remaining - 1;
            }

            let mut flush_results = Vec::new();
            generate_combinations(&indices, 0, 5, 0, &mut flush_results);

            for mask in flush_results {
                if let Some(hand) = Hand::try_from_cards(mask) {
                    if hand.hand_type == crate::hand::HandType::Poker {
                        results.push(hand);
                    }
                }
            }
        }
    }
}

fn generate_quads(hand: CardMask, groups: &[u64; 13], results: &mut Vec<Hand>) {
    for rank in 0..13 {
        let quad = groups[rank] << (rank * 4);
        if quad.count_ones() != 4 {
            continue;
        }

        let mut kickers = hand.0 & !quad;

        while kickers != 0 {
            let kicker = 1u64 << kickers.trailing_zeros();

            let cards = CardMask(quad | kicker);
            results.push(Hand::try_from_cards(cards).unwrap());

            kickers &= kickers - 1;
        }
    }
}

fn generate_full_houses(groups: &[u64; 13], results: &mut Vec<Hand>) {
    for trips_rank in 0..13 {
        let trips = generate_subsets(groups[trips_rank], 3);

        if trips.is_empty() {
            continue;
        }

        for pair_rank in 0..13 {
            if pair_rank == trips_rank {
                continue;
            }

            let pairs = generate_subsets(groups[pair_rank], 2);

            for &trip in &trips {
                for &pair in &pairs {
                    let cards = CardMask((trip << (trips_rank * 4)) | (pair << (pair_rank * 4)));

                    results.push(Hand::try_from_cards(cards).unwrap());
                }
            }
        }
    }
}

fn generate_straight_combinations(
    groups: &[u64; 5],
    index: usize,
    mask: u64,
    results: &mut Vec<CardMask>,
) {
    if index == 5 {
        results.push(CardMask(mask));
        return;
    }

    let mut remaining = groups[index];

    while remaining != 0 {
        let card = remaining & remaining.wrapping_neg();

        generate_straight_combinations(groups, index + 1, mask | card, results);

        remaining &= remaining - 1;
    }
}

fn generate_straights(hand: CardMask, results: &mut Vec<Hand>) {
    let hand = hand.twos_low();

    for start_rank in 0..9 {
        let mut groups = [0u64; 5];

        for i in 0..5 {
            groups[i] = hand.0 & (0xF << ((start_rank + i) * 4));
        }

        if groups.iter().any(|group| *group == 0) {
            continue;
        }

        let mut combinations = Vec::new();

        generate_straight_combinations(&groups, 0, 0, &mut combinations);

        for cards in combinations {
            let hand = Hand::try_from_cards(cards.twos_high()).unwrap();
            if crate::evaluator::HandRank(hand.strength).hand_type()
                == crate::evaluator::HandType::Straight
            {
                results.push(hand);
            }
        }
    }

    // Wheel straight
    let wheel_groups = [
        hand.0 & (0xF << (12 * 4)), // Ace
        hand.0 & (0xF << (0 * 4)),  // Two
        hand.0 & (0xF << (1 * 4)),  // Three
        hand.0 & (0xF << (2 * 4)),  // Four
        hand.0 & (0xF << (3 * 4)),  // Five
    ];

    if !wheel_groups.iter().any(|group| *group == 0) {
        let mut combinations = Vec::new();

        generate_straight_combinations(&wheel_groups, 0, 0, &mut combinations);

        for cards in combinations {
            let hand = Hand::try_from_cards(cards.twos_high()).unwrap();
            if crate::evaluator::HandRank(hand.strength).hand_type()
                == crate::evaluator::HandType::Straight
            {
                results.push(hand);
            }
        }
    }
}

fn generate_poker_hands(hand: CardMask, required_card: Option<Card>) -> Vec<Hand> {
    let mut results = Vec::new();

    // Flushes and Straight Flushes
    generate_flushes(hand, &mut results);

    let groups: [u64; 13] = std::array::from_fn(|rank| (hand.0 >> (rank * 4)) & 0xF);

    generate_quads(hand, &groups, &mut results);
    generate_full_houses(&groups, &mut results);
    generate_straights(hand, &mut results);

    if let Some(card) = required_card {
        results.retain(|mask| mask.cards.contains(card))
    }

    results
}

fn generate_all(hand: CardMask, required_card: Option<Card>) -> Vec<Hand> {
    let mut results = Vec::new();

    results.extend(generate_singles(hand, required_card));
    results.extend(generate_n_of_a_kind(hand, 2, required_card));
    results.extend(generate_n_of_a_kind(hand, 3, required_card));
    results.extend(generate_poker_hands(hand, required_card));

    results
}

pub fn generate_leads(hand: CardMask, required_card: Option<Card>) -> Vec<Hand> {
    debug_assert!(match required_card {
        None => true,
        Some(card) => hand.contains(card),
    });

    generate_all(hand, required_card)
}

pub fn generate_responses(hand: CardMask, current_hand: Hand) -> Vec<Hand> {
    let mut candidates = match current_hand.hand_type {
        crate::hand::HandType::Single => generate_singles(hand, None),
        crate::hand::HandType::Pair => generate_n_of_a_kind(hand, 2, None),
        crate::hand::HandType::Trips => generate_n_of_a_kind(hand, 3, None),
        crate::hand::HandType::Poker => generate_poker_hands(hand, None),
    };

    candidates.retain(|candidate| candidate.strength > current_hand.strength);
    candidates
}

#[cfg(test)]
mod tests {
    use crate::{
        card::{Rank, Suit},
        hand::HandType,
    };

    use super::*;

    #[test]
    fn test_empty_hand() {
        assert!(
            generate_responses(CardMask(0), Hand::try_from_cards(CardMask(1)).unwrap()).is_empty()
        );
        assert!(generate_leads(CardMask(0), None).is_empty());
    }

    #[test]
    fn test_single() {
        assert!(
            generate_leads(CardMask(0x1), None)
                == vec![Hand {
                    cards: CardMask(0x1),
                    hand_type: HandType::Single,
                    strength: 0
                }]
        );
    }

    #[test]
    fn test_four_same_rank() {
        let hand = CardMask(0xF << (4 * 6));
        let leads = generate_leads(hand, None);
        assert_eq!(leads.len(), 14);

        assert_eq!(
            leads.iter().fold(0, |acc, lead| {
                if lead.hand_type == HandType::Pair {
                    acc + 1
                } else {
                    acc
                }
            }),
            6
        );

        assert_eq!(
            leads.iter().fold(0, |acc, lead| {
                if lead.hand_type == HandType::Trips {
                    acc + 1
                } else {
                    acc
                }
            }),
            4
        );
    }

    #[test]
    fn test_straight() {
        let leads = generate_leads(CardMask(0x14121), None);
        assert_eq!(
            leads
                .iter()
                .filter(|lead| lead.hand_type == HandType::Poker)
                .count(),
            1,
            "{:?}",
            leads
        );
    }

    #[test]
    fn test_wheel_straight() {
        let leads = generate_leads(CardMask(0x1400000000121), None);
        assert_eq!(
            leads
                .iter()
                .filter(|lead| lead.hand_type == HandType::Poker)
                .count(),
            1,
            "{:?}",
            leads
        );
    }

    #[test]
    fn test_open() {
        let leads = generate_leads(
            CardMask(0x623851),
            Some(Card::new(Rank::Three, Suit::Diamonds)),
        );
        for lead in leads {
            assert!(lead.cards.contains(Card::new(Rank::Three, Suit::Diamonds)));
        }
    }

    #[test]
    fn test_single_response() {
        let hand = Hand::try_from_cards(CardMask(0x40000)).unwrap();
        let responses = generate_responses(CardMask(0x419D8C25B412E), hand);
        for response in responses {
            assert!(response.hand_type == HandType::Single);
            assert!(response.strength > hand.strength);
        }
    }

    #[test]
    fn test_pair_response() {
        let hand = Hand::try_from_cards(CardMask(0x500000)).unwrap();
        let responses = generate_responses(CardMask(0x419D8C2AB412E), hand);
        for response in responses {
            assert!(response.hand_type == HandType::Pair);
            assert!(response.strength > hand.strength);
        }
    }

    #[test]
    fn test_trips_response() {
        let hand = Hand::try_from_cards(CardMask(0x7000)).unwrap();
        let responses = generate_responses(CardMask(0x419D8C2AB012E), hand);
        for response in responses {
            assert!(response.hand_type == HandType::Trips);
            assert!(response.strength > hand.strength);
        }
    }

    #[test]
    fn test_poker_hands_response() {
        let hand = Hand::try_from_cards(CardMask(0x3000070000)).unwrap();
        let responses = generate_responses(CardMask(0x41908C2A8012E), hand);
        for response in responses {
            assert!(response.hand_type == HandType::Poker);
            assert!(response.strength > hand.strength);
        }
    }

    #[test]
    fn test_no_wins() {
        let hand = Hand::try_from_cards(CardMask(0x7000000000000)).unwrap();
        let responses = generate_responses(CardMask(0x019D8C2AB412E), hand);
        assert!(responses.is_empty());
    }
}
