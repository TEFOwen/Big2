use crate::card::Card;

pub struct Deck {
    cards: Vec<Card>,
}

impl Deck {
    pub fn new() -> Deck {
        let mut cards = Vec::with_capacity(52);
        for rank in 0u8..13 {
            for suit in 0u8..4 {
                cards.push(Card::new(unsafe { std::mem::transmute(rank) }, unsafe {
                    std::mem::transmute(suit)
                }));
            }
        }
        Deck { cards }
    }

    pub fn from_mask(mask: crate::card::CardMask) -> Deck {
        let mut cards = Vec::with_capacity(52);
        for i in 0..52 {
            let card_mask = crate::card::CardMask(1 << i);
            if mask.contains_mask(card_mask) {
                let card = Card::from_mask(card_mask);
                cards.push(card);
            }
        }
        Deck { cards }
    }

    pub fn shuffle(&mut self) {
        rand::seq::SliceRandom::shuffle(self.cards.as_mut_slice(), &mut rand::rng());
    }

    pub fn draw(&mut self) -> Option<Card> {
        self.cards.pop()
    }
}
