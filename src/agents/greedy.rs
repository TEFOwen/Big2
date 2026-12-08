use std::collections::HashMap;

use once_cell::sync::Lazy;
use rand_distr::Distribution;

use crate::{
    agents::Agent,
    card::CardMask,
    hand::{Hand, HandType},
    moves::Action,
};

static BASE_COST: Lazy<HashMap<HandType, f32>> = Lazy::new(|| {
    HashMap::from([
        (HandType::Single, 1.0),
        (HandType::Pair, 1.65),
        (HandType::Trips, 1.9),
        (HandType::Poker, 2.0),
    ])
});
static STRENGTH_PENALTY_CONSTANT: Lazy<HashMap<HandType, f32>> = Lazy::new(|| {
    HashMap::from([
        (HandType::Single, 0.3),
        (HandType::Pair, 0.2),
        (HandType::Trips, 0.15),
        (HandType::Poker, 0.10),
    ])
});

pub static BASE_COST_NEW: Lazy<HashMap<HandType, f32>> = Lazy::new(|| {
    HashMap::from([
        (HandType::Single, 1.3218306),
        (HandType::Pair, 0.009506284),
        (HandType::Trips, 1.3987876),
        (HandType::Poker, 1.9069525),
    ])
});
pub static STRENGTH_PENALTY_CONSTANT_NEW: Lazy<HashMap<HandType, f32>> = Lazy::new(|| {
    HashMap::from([
        (HandType::Single, 2.6654105),
        (HandType::Pair, 5.0),
        (HandType::Trips, 1.625995),
        (HandType::Poker, 2.50032),
    ])
});

const STRENGTH_PENALTY_STD_DEV: f64 = 0.2;
const BASE_COST_STD_DEV: f64 = 0.05;

const N_SINGLES: f32 = 52.0;
const N_PAIRS: f32 = 13.0;
const N_TRIPS: f32 = 13.0;
const N_STRAIGHTS: f32 = 10.0;
const N_FLUSHES: f32 = 1277.0;
const N_FULL_HOUSES: f32 = 13.0 * 12.0;
const N_FOUR_OF_A_KINDS: f32 = 13.0 * 12.0;
const N_STRAIGHT_FLUSHES: f32 = 10.0;

fn hand_strength_normalized(hand: &Hand) -> f32 {
    let strength = match hand.hand_type {
        HandType::Single => (hand.strength & 0x0FFF) as f32 / (N_SINGLES - 1.0),
        HandType::Pair => (hand.strength & 0x0FFF) as f32 / (N_PAIRS - 1.0),
        HandType::Trips => (hand.strength & 0x0FFF) as f32 / (N_TRIPS - 1.0),
        HandType::Poker => {
            let strength = (hand.strength & 0x0FFF) - 1;
            match crate::evaluator::HandRank(hand.strength).hand_type() {
                crate::evaluator::HandType::Straight => strength as f32 / N_STRAIGHTS / 5.0,
                crate::evaluator::HandType::Flush => strength as f32 / N_FLUSHES / 5.0 + 0.2,
                crate::evaluator::HandType::FullHouse => {
                    strength as f32 / N_FULL_HOUSES / 5.0 + 0.4
                }
                crate::evaluator::HandType::FourOfAKind => {
                    strength as f32 / N_FOUR_OF_A_KINDS / 5.0 + 0.6
                }
                crate::evaluator::HandType::StraightFlush => {
                    strength as f32 / N_STRAIGHT_FLUSHES / 5.0 + 0.8
                }
                _ => unreachable!(),
            }
        }
    };

    debug_assert!(
        strength >= 0.0 && strength <= 1.0,
        "Strength for hand {:?} is out of bounds: {}",
        hand,
        strength
    );

    strength
}

#[derive(Clone, Debug)]
pub struct GreedyAgent {
    pub strength_penalty_constant: HashMap<HandType, f32>,
    pub base_cost: HashMap<HandType, f32>,
}

impl GreedyAgent {
    pub fn new() -> Self {
        GreedyAgent {
            strength_penalty_constant: STRENGTH_PENALTY_CONSTANT_NEW.clone(),
            base_cost: BASE_COST_NEW.clone(),
        }
    }

    pub fn new_with_weights(
        strength_penalty_constant: HashMap<HandType, f32>,
        base_cost: HashMap<HandType, f32>,
    ) -> Self {
        GreedyAgent {
            strength_penalty_constant,
            base_cost,
        }
    }

    pub fn mutate(&self) -> Self {
        let mut new_strength_penalty_constant = self.strength_penalty_constant.clone();
        let mut new_base_cost = self.base_cost.clone();

        let mut rng = rand::rng();
        let strength_normal = rand_distr::Normal::new(0.0, STRENGTH_PENALTY_STD_DEV).unwrap();
        for (_, value) in new_strength_penalty_constant.iter_mut() {
            let noise = strength_normal.sample(&mut rng) as f32;
            *value = (*value + noise).clamp(0.0, 5.0);
        }

        let base_normal = rand_distr::Normal::new(0.0, BASE_COST_STD_DEV).unwrap();
        for (_, value) in new_base_cost.iter_mut() {
            let noise = base_normal.sample(&mut rng) as f32;
            *value = (*value + noise).clamp(0.0, 5.0);
        }

        Self {
            strength_penalty_constant: new_strength_penalty_constant,
            base_cost: new_base_cost,
        }
    }

    fn strength_penalty(&self, hand: &Hand) -> f32 {
        self.strength_penalty_constant.get(&hand.hand_type).unwrap()
            * (1.0 - hand_strength_normalized(hand))
    }

    fn combination_cost(&self, hand: &Hand) -> f32 {
        self.base_cost.get(&hand.hand_type).unwrap() + self.strength_penalty(hand)
    }

    fn evaluate(&self, mask: CardMask, cache: &mut HashMap<CardMask, f32>) -> f32 {
        if mask.count() == 0 {
            return 0.0;
        }

        if let Some(&value) = cache.get(&mask) {
            return value;
        }

        let first_card = CardMask(1 << mask.0.trailing_zeros());
        let combinations = crate::moves::generate_leads(mask, None);
        let mut best_cost = f32::INFINITY;

        for combination in combinations {
            if !combination.cards.contains_mask(first_card) {
                continue;
            }

            let remaining = mask.remove_mask(combination.cards);

            let cost = self.combination_cost(&combination) + self.evaluate(remaining, cache);

            best_cost = best_cost.min(cost);
        }

        cache.insert(mask, best_cost);
        best_cost
    }

    // fn remaining_cards_cost(&self, opponent_card_count: u8) -> f32 {
    //     1.0 / (opponent_card_count as f32 - 0.99)
    // }

    fn remaining_cards_cost(&self, opponent_card_count: u8) -> f32 {
        (-(opponent_card_count as f32) / 2.0 + 3.0).exp()
    }
}

impl Agent for GreedyAgent {
    fn select_action(
        &mut self,
        observation: &crate::game::Observation,
        legal_actions: &[crate::moves::Action],
    ) -> usize {
        // println!();
        // println!("******* GREEDY AGENT *******");
        // println!("Considering hand: {}", observation.hand);

        let mut cache = HashMap::new();
        let costs = legal_actions.iter().map(|action| match action {
            Action::Pass => {
                self.evaluate(observation.hand, &mut cache)
                    + self.remaining_cards_cost(observation.opponent_card_count)
            }
            Action::Play(hand) => {
                -self.combination_cost(hand)
                    + self.evaluate(observation.hand.remove_mask(hand.cards), &mut cache)
            }
        });

        let mut best_cost = f32::INFINITY;
        let mut best_index = 0;
        for (index, cost) in costs.enumerate() {
            if cost < best_cost {
                best_cost = cost;
                best_index = index;
            }
        }

        debug_assert!(best_cost.is_finite());

        #[cfg(debug_assertions)]
        {
            println!();
            println!("****** GREEDY AGENT ******");
            println!("Action: {}", legal_actions[best_index]);
        }

        // println!(
        //     "Best action: {}, with cost: {}",
        //     legal_actions[best_index], best_cost
        // );
        // if let Action::Play(hand) = &legal_actions[best_index] {
        //     println!("Combination cost: {}", combination_cost(hand));
        //     println!(
        //         "Remaining hand cost: {}",
        //         evaluate(observation.hand.remove_mask(hand.cards), &mut cache)
        //     );
        // } else {
        //     println!(
        //         "Remaining hand cost: {}",
        //         evaluate(observation.hand, &mut cache)
        //     );
        // }

        best_index
    }
}
