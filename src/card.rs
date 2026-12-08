use std::fmt::Display;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Suit {
    Diamonds = 0,
    Clubs = 1,
    Hearts = 2,
    Spades = 3,
}

impl Display for Suit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Suit::Diamonds => write!(f, "d"),
            Suit::Clubs => write!(f, "c"),
            Suit::Hearts => write!(f, "h"),
            Suit::Spades => write!(f, "s"),
        }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Rank {
    Three = 0,
    Four = 1,
    Five = 2,
    Six = 3,
    Seven = 4,
    Eight = 5,
    Nine = 6,
    Ten = 7,
    Jack = 8,
    Queen = 9,
    King = 10,
    Ace = 11,
    Two = 12,
}

impl Display for Rank {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Rank::Three => write!(f, "3"),
            Rank::Four => write!(f, "4"),
            Rank::Five => write!(f, "5"),
            Rank::Six => write!(f, "6"),
            Rank::Seven => write!(f, "7"),
            Rank::Eight => write!(f, "8"),
            Rank::Nine => write!(f, "9"),
            Rank::Ten => write!(f, "T"),
            Rank::Jack => write!(f, "J"),
            Rank::Queen => write!(f, "Q"),
            Rank::King => write!(f, "K"),
            Rank::Ace => write!(f, "A"),
            Rank::Two => write!(f, "2"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Card {
    pub suit: Suit,
    pub rank: Rank,
}

impl Card {
    pub fn new(rank: Rank, suit: Suit) -> Self {
        Card { rank, suit }
    }

    pub fn index(self) -> u8 {
        self.rank as u8 * 4 + self.suit as u8
    }

    pub fn from_index(index: u8) -> Self {
        assert!(index < 52);
        Card {
            rank: unsafe { std::mem::transmute(index / 4) },
            suit: unsafe { std::mem::transmute(index % 4) },
        }
    }

    pub fn mask(self) -> CardMask {
        CardMask(1 << self.index())
    }

    pub fn from_mask(mask: CardMask) -> Self {
        debug_assert!(mask.0.count_ones() == 1);
        let index = mask.0.trailing_zeros() as u8;
        Card::from_index(index)
    }

    pub fn from_str(input: impl AsRef<str>) -> Option<Self> {
        let input = input.as_ref();
        let mut chars = input.chars();

        let Some(first) = chars.next() else {
            return None;
        };
        let rank = match first {
            '3' => Rank::Three,
            '4' => Rank::Four,
            '5' => Rank::Five,
            '6' => Rank::Six,
            '7' => Rank::Seven,
            '8' => Rank::Eight,
            '9' => Rank::Nine,
            'T' | 't' => Rank::Ten,
            'J' | 'j' => Rank::Jack,
            'Q' | 'q' => Rank::Queen,
            'K' | 'k' => Rank::King,
            'A' | 'a' => Rank::Ace,
            '2' => Rank::Two,
            _ => return None,
        };

        let Some(second) = chars.next() else {
            return None;
        };
        let suit = match second {
            'd' | 'D' => Suit::Diamonds,
            'c' | 'C' => Suit::Clubs,
            'h' | 'H' => Suit::Hearts,
            's' | 'S' => Suit::Spades,
            _ => return None,
        };

        Some(Card { rank, suit })
    }
}

impl Display for Card {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}", self.rank, self.suit)
    }
}

#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CardMask(pub u64);

impl CardMask {
    pub const EMPTY: CardMask = CardMask(0);
    pub const FULL: CardMask = CardMask((1 << 52) - 1);

    pub fn contains(self, card: Card) -> bool {
        (self.0 & card.mask().0) != 0
    }

    pub fn remove(self, card: Card) -> CardMask {
        CardMask(self.0 & !card.mask().0)
    }

    pub fn count(self) -> u32 {
        self.0.count_ones()
    }

    pub fn contains_mask(self, mask: CardMask) -> bool {
        (self.0 & mask.0) == mask.0
    }

    pub fn remove_mask(self, mask: CardMask) -> CardMask {
        CardMask(self.0 & !mask.0)
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    // Returns a new CardMask with the twos moved to the lowest bits.7
    // Used for poker hand evaluation
    pub fn twos_low(self) -> CardMask {
        let twos = self.0 & 0x000F_0000_0000_0000;
        CardMask((twos ^ self.0) << 4 | (twos >> 48))
    }

    pub fn twos_high(self) -> CardMask {
        let twos = self.0 & 0x0000_0000_0000_000F;
        CardMask(self.0 >> 4 | (twos << 48))
    }
}

impl Display for CardMask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for i in 0..52 {
            if self.0 & (1 << i) != 0 {
                let card = Card::from_index(i);
                write!(f, "{} ", card)?;
            }
        }
        Ok(())
    }
}

impl std::ops::BitOr for CardMask {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        CardMask(self.0 | rhs.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_twos_low() {
        let cards = CardMask(0x0003_0000_0000_0003);
        assert!(cards.twos_low().0 == 0x0000_0000_0000_0033);
    }

    #[test]
    fn test_twos_high() {
        let cards = CardMask(0x0000_0000_0000_0033);
        assert!(cards.twos_high().0 == 0x0003_0000_0000_0003);
    }
}
