//! The cards (FR-007): 512 bytes of the heap each, dirty when an old object in them got a pointer to a young one. A run
//! has one byte per card, and a list has the dirty ones, so that a minor collection does not look at the clean ones.

use crate::params::CARD_SIZE;
use crate::space::Space;

/// The addresses of the dirty cards.
#[derive(Debug, Default)]
pub(crate) struct DirtyCards(Vec<usize>);

impl DirtyCards {
    /// Makes the card of `address` dirty; an address outside the heap has none.
    pub(crate) fn add(&mut self, space: &mut Space, address: usize) {
        if space.run_at_mut(address).is_some_and(|run| run.dirty_card(address)) {
            self.0.push(address - address % CARD_SIZE);
        }
    }

    /// The dirty cards, which are clean from now on.
    pub(crate) fn take(&mut self, space: &mut Space) -> Vec<usize> {
        let cards = std::mem::take(&mut self.0);
        for &card in &cards {
            // The run is there: a run is only freed after a collection, which cleans every card first.
            if let Some(run) = space.run_at_mut(card) {
                run.clean_card(card);
            }
        }
        cards
    }
}
