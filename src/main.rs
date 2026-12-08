#![allow(dead_code, unused)]

use crate::card::CardMask;

mod agents;
mod card;
mod deck;
mod evaluator;
mod game;
mod game_runner;
mod hand;
mod moves;

fn main() {
    load_hand_ranks();

    batch_agent_vs_agent(
        [
            Box::new(agents::GreedyAgent::new()),
            Box::new(agents::RandomAgent),
        ],
        10000,
        CardMask(0xFFFF),
        3,
        true,
    );

    let deck = CardMask(0xFFFF);
    let n_cards = 4;
    let n_iterations = 5000000;
    let iteration_points = &[2000000, 5000000];

    println!(
        "Training MCCFR agent with {n_iterations} iterations on a {} card deck and {n_cards} hole cards...",
        deck.count()
    );

    fn output_progress(
        iteration: usize,
        deck: CardMask,
        n_cards: u32,
        table: &agents::cfr::RegretTable,
    ) {
        let wins = batch_agent_vs_agent(
            [
                Box::new(agents::CfrAgent::new(game::Player::Player1, table.clone())),
                Box::new(agents::GreedyAgent::new()),
            ],
            100000,
            deck,
            n_cards,
            false,
        );
        let winrate = wins[0] as f64 / (wins[0] + wins[1]) as f64;
        println!(
            "{iteration} iterations: CfrAgent winrate against GreedyAgent: {:.2}%",
            winrate * 100.0
        );
    }

    let start = std::time::Instant::now();
    let tables = agents::cfr::external_sampling_train_many(deck, n_cards, iteration_points, |t| {
        let wins = batch_agent_vs_agent(
            [
                Box::new(agents::CfrAgent::new(game::Player::Player1, t.clone())),
                Box::new(agents::GreedyAgent::new()),
            ],
            10000,
            deck,
            n_cards,
            false,
        );
        let winrate = wins[0] as f64 / (wins[0] + wins[1]) as f64;
        winrate * 100.0
    });
    let duration = start.elapsed();
    println!("Training completed in {:?}", duration);
    // output_progress(n_iterations, deck, n_cards, &table);

    let wins = batch_agent_vs_agent(
        [
            Box::new(agents::CfrAgent::new(
                game::Player::Player1,
                tables.first().unwrap().1.clone(),
            )),
            Box::new(agents::CfrAgent::new(
                game::Player::Player2,
                tables.last().unwrap().1.clone(),
            )),
        ],
        10000,
        deck,
        n_cards,
        false,
    );
    let winrate = wins[1] as f64 / (wins[0] + wins[1]) as f64;
    println!(
        "5000000 CfrAgent winrate against 2000000 CfrAgent: {:.2}%",
        winrate * 100.0
    );

    // let table = agents::cfr::RegretTable::default();
    // output_progress(0, deck, n_cards, &table);

    // for n_iterations in [10, 50, 200] {
    //     let table = agents::cfr::train(deck, n_cards, n_iterations);
    //     output_progress(n_iterations, deck, n_cards, &table);
    // }

    // simulated_annealing();

    // let old_weights = agents::GreedyAgent::new();
    // let new_weights = agents::GreedyAgent {
    //     base_cost: crate::agents::greedy::BASE_COST_NEW.clone(),
    //     strength_penalty_constant: crate::agents::greedy::STRENGTH_PENALTY_CONSTANT_NEW.clone(),
    // };

    // loop {
    //     println!();
    //     println!("*************************");
    //     println!("******** NEW GAME *******");
    //     println!("*************************");
    //     human_vs(Box::new(new_weights.clone()), CardMask::FULL, 17);
    //     println!("Press Enter to play again, or Ctrl+C to exit.");
    //     let mut input = String::new();
    //     std::io::stdin().read_line(&mut input).unwrap();
    // }

    // batch_agent_vs_agent(
    //     [
    //         Box::new(agents::RandomAgent),
    //         Box::new(agents::GreedyAgent::new()),
    //     ],
    //     10000,
    //     17,
    //     true,
    // );

    // batch_agent_vs_agent(
    //     [Box::new(old_weights), Box::new(new_weights)],
    //     10000,
    //     17,
    //     true,
    // );
}

fn f0(mutated_agent: &agents::greedy::GreedyAgent) -> f32 {
    let wins = batch_agent_vs_agent(
        [
            Box::new(agents::greedy::GreedyAgent::new()),
            Box::new(mutated_agent.clone()),
        ],
        1000,
        CardMask::FULL,
        17,
        false,
    );
    1.0 - wins[1] as f32 / (wins[0] + wins[1]) as f32
}

fn simulated_annealing() {
    let mut current = agents::greedy::GreedyAgent::new();
    let mut current_x = 0.5;

    println!("Initial steps...");
    let mut initial_steps = Vec::new();
    while initial_steps.len() < 25 {
        let mutated = current.mutate();
        let x = f0(&mutated);
        if x > current_x {
            initial_steps.push(x - current_x);
            if initial_steps.len() % 5 == 0 {
                println!("{}/25", initial_steps.len());
            }
        }
    }

    let f_bar = initial_steps.into_iter().fold(0.0, |acc, x| acc + x) / 25.0;
    let mut t = -f_bar / 0.8_f32.ln();

    println!(
        "Starting simulated annealing with initial temperature: {}",
        t
    );

    const ALPHA: f32 = 0.95;
    const MAX_TRIALS: usize = 500;
    const MAX_ACCEPTANCES: usize = (0.6 * MAX_TRIALS as f32) as usize;

    let mut best_x = current_x;

    let mut acceptances = 0;
    let mut trials = 0;
    loop {
        let mutated = current.mutate();
        let x = f0(&mutated);
        if x < current_x {
            current = mutated;
            current_x = x;
            acceptances += 1;

            if x < best_x {
                best_x = x;
                println!("New best agent {:?} @ {}", current, x);
            }
        } else {
            let p = ((current_x - x) / t).exp();
            if rand::random::<f32>() < p {
                current = mutated;
                current_x = x;
                acceptances += 1;
            }
        }

        trials += 1;
        if trials > MAX_TRIALS || acceptances > MAX_ACCEPTANCES {
            trials = 0;
            acceptances = 0;
            t = t * ALPHA;
            println!("**** New temperature: {}", t);
        }
    }
}

fn human_vs(agent: Box<dyn agents::Agent>, deck: CardMask, n_cards: u32) {
    let mut agents: [Box<dyn agents::Agent>; 2] = [Box::new(agents::HumanAgent), agent];

    let state = game_runner::random_game_state(deck, n_cards);
    let (final_state, _) = game_runner::run_game(state, &mut agents).unwrap();

    match final_state.winner.unwrap() {
        game::Player::Player1 => println!("You win!"),
        game::Player::Player2 => println!("Agent wins!"),
    }

    if final_state.winner == Some(game::Player::Player1) && !final_state.hands[1].is_empty() {
        println!("Agent left with: {}", final_state.hands[1]);
    }
}

fn batch_agent_vs_agent(
    mut agents: [Box<dyn agents::Agent>; 2],
    n_games: u32,
    deck: CardMask,
    n_cards: u32,
    output: bool,
) -> [usize; 2] {
    let mut wins = [0usize; 2];
    let mut total_steps = 0;

    if output {
        println!("Running {} games...", n_games);
    }

    let start = std::time::Instant::now();
    for _ in 0..n_games {
        let state = game_runner::random_game_state(deck, n_cards);
        let (final_state, steps) = game_runner::run_game(state, &mut agents).unwrap();
        let Some(winner) = final_state.winner else {
            panic!("Game ended without a winner");
        };
        debug_assert!(final_state.hands[winner.index()].is_empty());

        total_steps += steps;
        wins[winner.index()] += 1;
    }
    let duration = start.elapsed();

    if output {
        println!(
            "Wins: {:?}, {} {} card games in {:?} ({:?} per game), {} steps per game",
            wins,
            n_games,
            n_cards,
            duration,
            duration / n_games,
            total_steps as f64 / n_games as f64
        );
    }

    wins
}

fn load_hand_ranks() {
    println!("Loading hand ranks...");
    let _ = evaluator::HAND_RANKS[0];
}

fn generate_random_hands(count: usize, hand_size: u32) -> Vec<CardMask> {
    let mut hands = Vec::with_capacity(count);
    for _ in 0..count {
        let mut hand = CardMask(0);
        while hand.count() < hand_size {
            let card = rand::random::<u8>() % 52;
            hand = hand | CardMask(1 << card);
        }
        hands.push(hand);
    }
    hands
}

fn benchmark_lead_generation() {
    println!("Benchmarking...");

    let n = 1_000_000;

    let hands = generate_random_hands(n, 13);

    let start = std::time::Instant::now();
    for hand in &hands {
        let _responses = moves::generate_leads(*hand, None);
    }
    let duration = start.elapsed();
    println!("Done {} all valid hands for 13 cards in {:?}", n, duration);

    let hands = generate_random_hands(n, 17);

    let start = std::time::Instant::now();
    for hand in &hands {
        let _responses = moves::generate_leads(*hand, None);
    }
    let duration = start.elapsed();
    println!("Done {} all valid hands for 17 cards in {:?}", n, duration);
}
