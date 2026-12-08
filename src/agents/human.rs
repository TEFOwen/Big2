use crate::card::{Card, CardMask};

use super::Agent;

pub struct HumanAgent;

impl Agent for HumanAgent {
    fn select_action(
        &mut self,
        observation: &crate::game::Observation,
        legal_actions: &[crate::moves::Action],
    ) -> usize {
        println!();
        println!("******* YOUR TURN *******");
        if let Some(current_hand) = &observation.current_hand {
            println!("Opponent played: {}", current_hand);
        } else {
            if let Some(required_card) = &observation.required_card {
                println!("You're start, required card: {}", required_card);
            } else {
                println!("Opponent passed");
            }
        }

        println!("Your hand: {}", observation.hand);
        println!("Opponent has {} cards", observation.opponent_card_count);
        // println!("Played cards: {}", observation.played_cards);

        'outer: loop {
            if legal_actions.len() == 1 && matches!(legal_actions[0], crate::moves::Action::Pass) {
                print!("Press enter to pass...");
                std::io::Write::flush(&mut std::io::stdout()).unwrap();
                let mut input = String::new();
                std::io::stdin().read_line(&mut input).unwrap();
                return 0;
            }

            print!("Select an action: ");
            std::io::Write::flush(&mut std::io::stdout()).unwrap();

            let mut input = String::new();
            std::io::stdin().read_line(&mut input).unwrap();

            let input = input.trim().to_lowercase();

            if input == "pass" || input == "p" {
                let Some(action_index) = legal_actions
                    .iter()
                    .position(|action| matches!(action, crate::moves::Action::Pass))
                else {
                    println!("Cannot pass, you must play a hand.");
                    continue 'outer;
                };
                return action_index;
            }

            if input == "?" || input == "h" || input == "help" {
                println!("Legal actions:");
                for action in legal_actions {
                    println!("  {}", action);
                }
                continue 'outer;
            }

            let cards_str = input.split_whitespace().map(Card::from_str);
            let mut cards = CardMask(0);
            for card in cards_str {
                let Some(card) = card else {
                    println!("Invalid action. Please enter a hand or 'pass'.");
                    continue 'outer;
                };
                if cards.contains_mask(card.mask()) {
                    println!("Duplicate card: {}", card);
                    continue 'outer;
                }
                cards.0 |= card.mask().0;
            }

            let action_index = legal_actions.iter().position(|action| match action {
                crate::moves::Action::Play(hand) => hand.cards == cards,
                crate::moves::Action::Pass => false,
            });

            if let Some(index) = action_index {
                return index;
            } else {
                println!("Invalid action. Please enter a hand or 'pass'.");
            }
        }
    }
}
