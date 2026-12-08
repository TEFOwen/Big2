use std::hash::{Hash, Hasher};

use rustc_hash::{FxHashMap as HashMap, FxHasher};

use crate::{
    agents::Agent,
    card::CardMask,
    game::{GameState, Observation, Player, apply_action, legal_actions, observe},
    game_runner::random_game_state,
    moves::Action,
};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct DecisionRecord {
    observation: Observation,
    action: Action,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct InformationSet {
    player: Player,
    // history: Vec<DecisionRecord>,
    // history_hash: u64,
    observation: Observation,
}

impl Hash for InformationSet {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.player.hash(state);
        // self.history_hash.hash(state);
        self.observation.hash(state);
    }
}

impl InformationSet {
    fn new(
        player: Player,
        // history: &History,
        observation: Observation,
    ) -> Self {
        Self {
            player,
            // history: history.records.clone(),
            // history_hash: history.hash(),
            observation,
        }
    }
}

#[derive(Default)]
struct History {
    records: Vec<DecisionRecord>,
    hashes: Vec<u64>,
}

impl History {
    fn push(&mut self, record: DecisionRecord) {
        let previous_hash = self.hash();
        let new_hash = next_hash(previous_hash, &record);
        self.records.push(record);
        self.hashes.push(new_hash);
    }

    fn pop(&mut self) {
        self.records.pop();
        self.hashes.pop();
    }

    fn hash(&self) -> u64 {
        self.hashes.last().copied().unwrap_or(0)
    }
}

fn next_hash(previous: u64, record: &DecisionRecord) -> u64 {
    let mut hasher = FxHasher::default();
    previous.hash(&mut hasher);
    record.hash(&mut hasher);
    hasher.finish()
}

#[derive(Clone)]
struct RegretNode {
    actions: Vec<Action>,
    regrets: Vec<f64>,
    strategy_sum: Vec<f64>,
}

#[derive(Default, Clone)]
pub struct RegretTable {
    nodes: HashMap<InformationSet, RegretNode>,
}

impl RegretTable {
    pub fn size(&self) -> usize {
        self.nodes.len()
    }
}

#[derive(Default)]
struct CfrNodeUpdate {
    actions: Vec<Action>,
    regret_updates: Vec<f64>,
    strategy_updates: Vec<f64>,
}

#[derive(Default)]
struct CfrUpdates {
    nodes: HashMap<InformationSet, CfrNodeUpdate>,
}

pub struct CfrAgent {
    player: Player,
    regret_table: RegretTable,
    history: History,
}

impl CfrAgent {
    pub fn new(player: Player, regret_table: RegretTable) -> Self {
        Self {
            player,
            regret_table,
            history: Default::default(),
        }
    }

    fn sample_action(&self, information_set: &InformationSet, legal_actions: &[Action]) -> usize {
        let strategy = self
            .regret_table
            .get_average_strategy(information_set, legal_actions);

        debug_assert_eq!(strategy.len(), legal_actions.len());
        debug_assert!((strategy.iter().sum::<f64>() - 1.0).abs() < 1e-9);

        sample_action(&strategy)
    }
}

impl Agent for CfrAgent {
    fn select_action(&mut self, observation: &Observation, legal_actions: &[Action]) -> usize {
        let information_set = InformationSet::new(
            self.player,
            // &self.history,
            observation.clone(),
        );

        let action_index = self.sample_action(&information_set, legal_actions);

        self.history.push(DecisionRecord {
            observation: observation.clone(),
            action: legal_actions[action_index].clone(),
        });

        action_index
    }

    fn reset(&mut self) {
        self.history = Default::default();
    }
}

fn sample_action(strategy: &[f64]) -> usize {
    let r: f64 = rand::random();
    let mut cumulative = 0.0;

    for (i, &probability) in strategy.iter().enumerate() {
        cumulative += probability;
        if r < cumulative {
            return i;
        }
    }

    strategy.len() - 1
}

fn train_inner(
    mut train_func: impl FnMut(&mut RegretTable, usize),
    evaluate: impl Fn(&RegretTable) -> f64,
    iterations: usize,
) -> RegretTable {
    let mut regret_table = RegretTable::default();
    let report_every = (iterations / 10).max(1);

    for i in 1..=iterations {
        train_func(&mut regret_table, i);
        if i % report_every == 0 || i == iterations {
            println!(
                "Iteration {}/{}: Evaluation: {:.6}, nodes: {}",
                i,
                iterations,
                evaluate(&regret_table),
                regret_table.nodes.len()
            );
        }
    }

    regret_table
}

pub fn train(
    deck: CardMask,
    n_cards: u32,
    iterations: usize,
    evaluate: impl Fn(&RegretTable) -> f64,
) -> RegretTable {
    train_inner(
        |regret_table, iteration| cfr_iteration(deck, n_cards, regret_table, iteration),
        evaluate,
        iterations,
    )
}

pub fn external_sampling_train(
    deck: CardMask,
    n_cards: u32,
    iterations: usize,
    evaluate: impl Fn(&RegretTable) -> f64,
) -> RegretTable {
    train_inner(
        |regret_table, iteration| {
            external_sampling_cfr_iteration(deck, n_cards, regret_table, iteration)
        },
        evaluate,
        iterations,
    )
}

pub fn external_sampling_train_many(
    deck: CardMask,
    n_cards: u32,
    iterations: &[usize],
    evaluate: impl Fn(&RegretTable) -> f64,
) -> Vec<(usize, RegretTable)> {
    let mut tables = Vec::new();
    train_inner(
        |regret_table, iteration| {
            external_sampling_cfr_iteration(deck, n_cards, regret_table, iteration);
            if iterations.contains(&iteration) {
                tables.push((iteration, regret_table.clone()));
            }
        },
        evaluate,
        iterations[iterations.len() - 1],
    );
    tables
}

fn generate_combinations(deck: CardMask, n: u32) -> Vec<CardMask> {
    if n == 0 {
        return vec![CardMask(0)];
    }
    if deck.count() < n {
        return Vec::new();
    }

    let mut combinations = Vec::new();
    let mut remaining = deck;
    loop {
        if remaining.is_empty() {
            break;
        }
        let i = remaining.0.trailing_zeros();
        let card_mask = CardMask(1 << i);
        remaining = remaining.remove_mask(card_mask);

        for sub_combination in generate_combinations(remaining, n - 1) {
            combinations.push(card_mask | sub_combination);
        }
    }

    debug_assert!(combinations.len() == super::choose(deck.count() as usize, n as usize));

    combinations
}

fn enumerate_deals(deck: CardMask, n: u32) -> Vec<GameState> {
    let n_cards = deck.0.count_ones();
    debug_assert!(
        n <= n_cards / 2,
        "Cannot deal more than half the cards to one player"
    );
    let n_deals = super::choose(n_cards as usize, n as usize)
        * super::choose((n_cards - n) as usize, n as usize);
    let mut deals = Vec::with_capacity(n_deals);
    let player1_hands = generate_combinations(deck, n);

    for hand1 in player1_hands {
        let remaining_deck = deck.remove_mask(hand1);
        let player2_hands = generate_combinations(remaining_deck, n);

        for hand2 in player2_hands {
            let game_state = crate::game::game_state_with_hands([hand1, hand2]);
            deals.push(game_state);
        }
    }

    deals
}

fn cfr(
    game_state: &GameState,
    // histories: &mut [History; 2],
    reach: [f64; 2],
    regret_table: &RegretTable,
    regret_updates: &mut CfrUpdates,
    chance_reach: f64,
) -> f64 {
    if let Some(winner) = game_state.winner {
        return match winner {
            Player::Player1 => 1.0,
            Player::Player2 => -1.0,
        };
    }

    let player = game_state.current_player;
    let observation = observe(game_state, player);

    let information_set = InformationSet::new(
        player,
        // &histories[player.index()],
        observation.clone(),
    );

    let (strategy, legal_actions) =
        regret_table.get_strategy(&information_set, || legal_actions(game_state));

    let mut action_values = Vec::with_capacity(legal_actions.len());
    for (i, action) in legal_actions.iter().enumerate() {
        let mut next_reach = reach;
        next_reach[player.index()] *= strategy[i];

        // histories[player.index()].push(DecisionRecord {
        //     observation: observation.clone(),
        //     action: action.clone(),
        // });

        let next_state = apply_action(game_state, action).expect("Legal action should not fail");
        let value = cfr(
            &next_state,
            // histories,
            next_reach,
            regret_table,
            regret_updates,
            chance_reach,
        );

        // histories[player.index()].pop();
        action_values.push(value);
    }

    let ret_node_value: f64 = strategy
        .iter()
        .zip(&action_values)
        .map(|(&s, &v)| s * v)
        .sum();

    if player == Player::Player2 {
        for i in 0..action_values.len() {
            action_values[i] = -action_values[i];
        }
    }

    let node_value: f64 = strategy
        .iter()
        .zip(&action_values)
        .map(|(&s, &v)| s * v)
        .sum();

    let regret_values = action_values
        .into_iter()
        .map(|v| reach[1 - player.index()] * chance_reach * (v - node_value));
    let strategy_updates = strategy.into_iter().map(|s| reach[player.index()] * s);

    if let Some(entry) = regret_updates.nodes.get_mut(&information_set) {
        entry
            .regret_updates
            .iter_mut()
            .zip(regret_values)
            .for_each(|(r, v)| *r += v);
        assert_eq!(entry.actions, legal_actions);
    } else {
        regret_updates.nodes.insert(
            information_set.clone(),
            CfrNodeUpdate {
                actions: legal_actions,
                regret_updates: regret_values.collect(),
                strategy_updates: strategy_updates.collect(),
            },
        );
    }

    ret_node_value
}

fn cfr_iteration(deck: CardMask, n_cards: u32, regret_table: &mut RegretTable, iteration: usize) {
    let deals = enumerate_deals(deck, n_cards);
    assert!(
        !deals.is_empty(),
        "No deals generated for the given deck and number of cards"
    );
    let chance_reach = 1.0 / deals.len() as f64;

    let mut updates = CfrUpdates::default();
    for deal in &deals {
        // let mut histories = [History::default(), History::default()];
        let value = cfr(
            deal,
            // &mut histories,
            [1.0, 1.0],
            regret_table,
            &mut updates,
            chance_reach,
        );
    }
    regret_table.apply_updates(updates, iteration, Player::Player1);

    let mut updates = CfrUpdates::default();
    for deal in &deals {
        // let mut histories = [History::default(), History::default()];
        let value = cfr(
            deal,
            // &mut histories,
            [1.0, 1.0],
            regret_table,
            &mut updates,
            chance_reach,
        );
    }
    regret_table.apply_updates(updates, iteration, Player::Player2);
}

fn evaluate(
    game_state: &GameState,
    histories: &mut [History; 2],
    regret_table: &RegretTable,
) -> f64 {
    if let Some(winner) = game_state.winner {
        return match winner {
            Player::Player1 => 1.0,
            Player::Player2 => -1.0,
        };
    }

    let player = game_state.current_player;
    let observation = observe(game_state, player);

    let information_set = InformationSet::new(
        player,
        // &histories[player.index()],
        observation.clone(),
    );

    let legal_actions = legal_actions(game_state);
    let average_strategy = regret_table.get_average_strategy(&information_set, &legal_actions);

    let mut action_values = Vec::with_capacity(legal_actions.len());
    for (i, action) in legal_actions.iter().enumerate() {
        // histories[player.index()].push(DecisionRecord {
        //     observation: observation.clone(),
        //     action: action.clone(),
        // });

        let next_state = apply_action(game_state, action).expect("Legal action should not fail");
        let value = evaluate(&next_state, histories, regret_table);

        // histories[player.index()].pop();

        action_values.push(value);
    }

    let ret_node_value: f64 = average_strategy
        .iter()
        .zip(&action_values)
        .map(|(&s, &v)| s * v)
        .sum();

    ret_node_value
}

fn evaluate_average_strategy(deck: CardMask, n_cards: u32, regret_table: &RegretTable) -> f64 {
    let deals = enumerate_deals(deck, n_cards);
    let mut total_value = 0.0;
    let d_prob = 1.0 / deals.len() as f64;

    for deal in deals {
        let mut histories = [History::default(), History::default()];

        total_value += d_prob * evaluate(&deal, &mut histories, regret_table);
    }

    total_value
}

fn external_sampling_cfr(
    game_state: &GameState,
    // histories: &mut [History; 2],
    update_player: Player,
    reach: f64,
    regret_table: &RegretTable,
    regret_updates: &mut CfrUpdates,
) -> f64 {
    if let Some(winner) = game_state.winner {
        return match winner {
            Player::Player1 => 1.0,
            Player::Player2 => -1.0,
        };
    }

    let player = game_state.current_player;
    let observation = observe(game_state, player);

    let information_set = InformationSet::new(
        player,
        // &histories[player.index()],
        observation.clone(),
    );

    let (strategy, legal_actions) =
        regret_table.get_strategy(&information_set, || legal_actions(game_state));

    if player == update_player {
        let mut action_values = Vec::with_capacity(legal_actions.len());

        for (i, action) in legal_actions.iter().enumerate() {
            // histories[player.index()].push(DecisionRecord {
            //     observation: observation.clone(),
            //     action: action.clone(),
            // });

            let next_state =
                apply_action(game_state, &action).expect("Legal action should not fail");
            let value = external_sampling_cfr(
                &next_state,
                // histories,
                update_player,
                reach * strategy[i],
                regret_table,
                regret_updates,
            );
            // histories[player.index()].pop();

            action_values.push(value);
        }

        let ret_node_value: f64 = strategy
            .iter()
            .zip(&action_values)
            .map(|(&s, &v)| s * v)
            .sum();

        if player == Player::Player2 {
            for i in 0..action_values.len() {
                action_values[i] = -action_values[i];
            }
        }

        let node_value: f64 = strategy
            .iter()
            .zip(&action_values)
            .map(|(&s, &v)| s * v)
            .sum();

        let regret_values = action_values.into_iter().map(|v| v - node_value);
        let strategy_updates = strategy.into_iter().map(|s| reach * s);

        if let Some(entry) = regret_updates.nodes.get_mut(&information_set) {
            entry
                .regret_updates
                .iter_mut()
                .zip(regret_values)
                .for_each(|(r, v)| *r += v);
            entry
                .strategy_updates
                .iter_mut()
                .zip(strategy_updates)
                .for_each(|(s, v)| *s += v);
            assert_eq!(entry.actions, legal_actions);
        } else {
            regret_updates.nodes.insert(
                information_set.clone(),
                CfrNodeUpdate {
                    actions: legal_actions,
                    regret_updates: regret_values.collect(),
                    strategy_updates: strategy_updates.collect(),
                },
            );
        }

        ret_node_value
    } else {
        let action_index: usize = sample_action(&strategy);
        let action = &legal_actions[action_index];

        // histories[player.index()].push(DecisionRecord {
        //     observation: observation.clone(),
        //     action: action.clone(),
        // });

        let next_state = apply_action(game_state, action).expect("Legal action should not fail");
        let value = external_sampling_cfr(
            &next_state,
            // histories,
            update_player,
            reach,
            regret_table,
            regret_updates,
        );

        // histories[player.index()].pop();

        value
    }
}

fn external_sampling_cfr_iteration(
    deck: CardMask,
    n_cards: u32,
    regret_table: &mut RegretTable,
    iteration: usize,
) {
    for player in [Player::Player1, Player::Player2] {
        let game_state = random_game_state(deck, n_cards);
        // let mut histories = [History::default(), History::default()];
        let mut updates = CfrUpdates::default();

        external_sampling_cfr(
            &game_state,
            // &mut histories,
            player,
            1.0,
            regret_table,
            &mut updates,
        );

        regret_table.apply_updates(updates, iteration, player);
    }
}

impl RegretNode {
    pub fn current_strategy(&self) -> Vec<f64> {
        let regret_sum = self.regrets.iter().fold(0.0, |acc, &r| acc + r.max(0.0));

        if regret_sum <= 0.0 {
            let num_actions = self.actions.len();
            return vec![1.0 / num_actions as f64; num_actions];
        }

        self.regrets
            .iter()
            .map(|&r| r.max(0.0) / regret_sum)
            .collect()
    }

    pub fn average_strategy(&self) -> Vec<f64> {
        let strategy_sum: f64 = self.strategy_sum.iter().sum();

        if strategy_sum <= 0.0 {
            let num_actions = self.actions.len();
            return vec![1.0 / num_actions as f64; num_actions];
        }

        self.strategy_sum
            .iter()
            .map(|&s| s / strategy_sum)
            .collect()
    }
}

impl RegretTable {
    fn get_strategy(
        &self,
        information_set: &InformationSet,
        get_legal_actions: impl FnOnce() -> Vec<Action>,
    ) -> (Vec<f64>, Vec<Action>) {
        match self.nodes.get(information_set) {
            Some(node) => (node.current_strategy(), node.actions.clone()),
            None => {
                let legal_actions = get_legal_actions();
                (
                    vec![1.0 / legal_actions.len() as f64; legal_actions.len()],
                    legal_actions,
                )
            }
        }
    }

    fn get_node_mut(
        &mut self,
        information_set: InformationSet,
        legal_actions: &[Action],
    ) -> &mut RegretNode {
        let node = self
            .nodes
            .entry(information_set)
            .or_insert_with(|| RegretNode {
                actions: legal_actions.to_vec(),
                regrets: vec![0.0; legal_actions.len()],
                strategy_sum: vec![0.0; legal_actions.len()],
            });
        debug_assert_eq!(node.actions, legal_actions);
        node
    }

    fn apply_updates(&mut self, updates: CfrUpdates, iteration: usize, update_player: Player) {
        for (information_set, update_node) in updates.nodes {
            if information_set.player != update_player {
                continue;
            }

            let regret_node = self.get_node_mut(information_set, &update_node.actions);

            let regret_delta = update_node.regret_updates;
            let strategy_delta = update_node.strategy_updates;

            assert_eq!(regret_node.regrets.len(), regret_delta.len());
            assert_eq!(regret_node.strategy_sum.len(), strategy_delta.len());

            for i in 0..update_node.actions.len() {
                regret_node.regrets[i] = (regret_node.regrets[i] + regret_delta[i]).max(0.0);
                regret_node.strategy_sum[i] += iteration as f64 * strategy_delta[i];
            }
        }
    }

    fn get_average_strategy(
        &self,
        information_set: &InformationSet,
        legal_actions: &[Action],
    ) -> Vec<f64> {
        match self.nodes.get(information_set) {
            Some(node) => {
                debug_assert_eq!(node.actions, legal_actions);
                node.average_strategy()
            }
            None => {
                vec![1.0 / legal_actions.len() as f64; legal_actions.len()]
            }
        }
    }
}
