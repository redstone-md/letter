//! How many tools of an open mail can say what they do.

use gpui::{App, Pixels, Window, px};

use super::{super::Reader, LONGEST_ADDRESS, Opened, module_actions};
use crate::shared::ui::{Ruler, wordy};

/// Size of the words on a tool.
const TEXT: f32 = 14.;
/// Size of the position and the address.
const NOTE: f32 = 12.;
/// A tool that shows its sign, and the gap behind it.
const SIGN: f32 = 34.;
/// What words bring along: the key, and air.
const WORDS: f32 = 28.;
/// The usual width of an action of a module.
const MODULE: f32 = 150.;
/// Everything else in the line beside the position and the address: the way
/// back, spam, delete and star, the stamp and the two arrows.
const AROUND: f32 = 370.;

impl Reader {
    /// How many of these tools have room for their words in the measured pane.
    /// The first ones are the usual ones, so the last ones lose them first.
    pub(super) fn wordy_tools(
        &self,
        labels: &[&str],
        mail: &Opened,
        window: &Window,
        cx: &App,
    ) -> usize {
        let ruler = Ruler::new(window);
        let position = self.position_words(mail.id, cx).unwrap_or_default();
        let session = self.session.read(cx);
        let account = mail.account.as_ref().and_then(|id| session.account(id));
        let address = account.map_or(px(0.), |it| ruler.words(&it.address, NOTE));
        let modules = module_actions(&self.session, cx).len() as f32;
        let signs = labels.len() as f32 * SIGN;
        let taken = ruler.words(&position, NOTE)
            + address.min(ruler.dp(LONGEST_ADDRESS))
            + ruler.dp(AROUND + modules * MODULE + signs);
        let words = labels
            .iter()
            .map(|label| ruler.words(label, TEXT) + ruler.dp(WORDS));
        let room: Pixels = self.width.unwrap_or_default() - taken;
        wordy(room, words)
    }
}
