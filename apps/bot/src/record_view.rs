//! The page to record a bot by playing, and the button to delete one.

use gpui::{AnyElement, Context, Div, div, prelude::*, px, rgb};
use gw_record::route::Step;

use crate::hub::{Hub, Question, Stage};
use crate::log::clock;
use crate::pages::{page, part};
use crate::search::Search;
use crate::style::{self, Look, button, heading, setting, small};
use crate::view::HubView;

impl HubView {
    pub fn record_page(&self, cx: &Context<Self>) -> Div {
        let stage = self.hub.stage();
        let line = match stage {
            Stage::None | Stage::Starting => self.record_button(stage, cx),
            Stage::Recording | Stage::Stopping => self.stop_button(stage, cx),
            Stage::Unsaved => self.save_line(cx),
        };
        let said = self.hub.said_about_recording().map(|(is_problem, text)| {
            let color = if is_problem { style::RED } else { style::GREEN };
            div().text_color(rgb(color)).child(text.to_owned())
        });
        page()
            .child(line)
            .children(said)
            .children(self.recorded(stage))
            .when(stage == Stage::None, |page| page.child(help()))
    }

    fn record_button(&self, stage: Stage, cx: &Context<Self>) -> Div {
        let why_not = self.hub.why_not_record();
        let name = self.hub.client().map(|client| client.name());
        let text = match (stage, why_not, name) {
            (Stage::Starting, ..) => "The recording begins...".into(),
            (_, Some(why), _) => why.to_owned(),
            (_, None, name) => format!(
                "Go to the outpost where the bot should start. Press the button, and play with {}.",
                name.unwrap_or_default()
            ),
        };
        let can = stage == Stage::None && why_not.is_none();
        let record = button("record", "Record", Look::Main, can)
            .min_w(px(84.))
            .on_click(Self::on_press(cx, Hub::record));
        setting("Record a bot by playing", text, record)
    }

    fn stop_button(&self, stage: Stage, cx: &Context<Self>) -> Div {
        let name = self.hub.recorded_client().unwrap_or_default();
        let text = format!(
            "Play now with {name}. {} so far, without long pauses.",
            clock(self.hub.recorded_time())
        );
        let stop = button(
            "stop-recording",
            "Stop recording",
            Look::Main,
            stage == Stage::Recording,
        )
        .on_click(Self::on_press(cx, |hub| hub.stop_recording()));
        setting("Recording", text, stop)
    }

    fn save_line(&self, cx: &Context<Self>) -> Div {
        let name = self.bot_name.read(cx).text().to_owned();
        let asks = |title, text, yes: AnyElement, cx: &Context<Self>| {
            // On the right, where Discard was, so that a double click discards nothing
            let no = button("no", "No", Look::Plain, true)
                .min_w(px(84.))
                .on_click(Self::on_press(cx, Hub::answer_no));
            setting(
                title,
                text,
                div().flex_none().flex().gap_2().child(yes).child(no),
            )
        };
        match self.hub.question() {
            Some(Question::Replace) => {
                let text = format!(
                    "There is a bot of yours named {}. It would be gone.",
                    name.trim()
                );
                let yes = button("replace-bot", "Replace it", Look::Main, true)
                    .on_click(cx.listener(|this, _, _, cx| this.save_recording(true, cx)));
                asks("Replace this bot?", text, yes.into_any_element(), cx)
            }
            Some(Question::Discard) => {
                let yes = button("discard-recording", "Discard it", Look::Main, true)
                    .on_click(Self::on_press(cx, Hub::discard_recording));
                let text = "What you have played is not saved yet, and would be gone.".to_owned();
                asks("Discard this recording?", text, yes.into_any_element(), cx)
            }
            Some(Question::Delete) | None => {
                let save = button(
                    "save-recording",
                    "Save",
                    Look::Main,
                    !name.trim().is_empty(),
                )
                .min_w(px(84.))
                .on_click(cx.listener(|this, _, _, cx| this.save_recording(false, cx)));
                let discard = button("ask-to-discard", "Discard", Look::Plain, true)
                    .on_click(Self::on_press(cx, Hub::discard_recording));
                let line = div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(self.bot_name.clone()))
                    .child(save)
                    .child(discard);
                part()
                    .child(heading("Save it as a bot"))
                    .child(small(
                        "It shows up in the list under \"My bots\". Do not use the name of your character.",
                    ))
                    .child(line)
            }
        }
    }

    fn save_recording(&mut self, replace: bool, cx: &mut Context<Self>) {
        let name = self.bot_name.read(cx).text().to_owned();
        self.hub.save_recording(&name, replace);
        if self.hub.stage() == Stage::None {
            self.bot_name.update(cx, Search::clear);
        }
        cx.notify();
    }

    /// What a bot would do that was recorded so far.
    fn recorded(&self, stage: Stage) -> Option<Div> {
        if stage == Stage::None || stage == Stage::Starting {
            return None;
        }
        let steps = self.hub.recorded_steps();
        let rows = steps.iter().enumerate().map(row);
        let nothing = steps.is_empty().then(|| small("Nothing yet."));
        let chests = match self.hub.recorded_chests() {
            0 => None,
            1 => Some("You went to 1 chest.".into()),
            count => Some(format!("You went to {count} chests.")),
        };
        let chests = chests.map(|count| {
            small(format!(
                "{count} They have no step, as they stand somewhere else each time: bots open those close to their way."
            ))
        });
        let answers = self.hub.misses_answers().then(|| {
            div().text_color(rgb(style::RED)).child(
                "Your answers to NPCs cannot be seen in this client. Only quests that you take or hand in are noted.",
            )
        });
        Some(
            part()
                .child(heading("The bot does this"))
                .children(answers)
                .children(nothing)
                .child(div().flex().flex_col().children(rows))
                .children(chests),
        )
    }

    /// Only for the bots of the user.
    pub fn delete_bot(&self, cx: &Context<Self>) -> Option<Div> {
        if !self.hub.is_own_bot() {
            return None;
        }
        let delete = |id, label, look| {
            button(id, label, look, true).on_click(Self::on_press(cx, Hub::delete_bot))
        };
        let line = match self.hub.question() {
            Some(Question::Delete) => {
                // Where Delete was, so that a double click deletes nothing
                let no = button("keep-bot", "Keep it", Look::Plain, true)
                    .min_w(px(84.))
                    .on_click(Self::on_press(cx, Hub::answer_no));
                let yes = delete("delete-bot", "Delete it", Look::Main);
                setting(
                    "Delete this bot?",
                    "Its file is deleted for good.",
                    div().flex_none().flex().gap_2().child(yes).child(no),
                )
            }
            _ => setting(
                "This is a bot of yours",
                "To change its steps, open its file with a text editor, and press \"Reload\" above the list.",
                delete("ask-to-delete", "Delete", Look::Plain).min_w(px(84.)),
            ),
        };
        let problem = self.hub.why_not_deleted().map(|why| {
            let why = format!("The bot could not be deleted: {why}");
            div().text_color(rgb(style::RED)).child(why)
        });
        Some(div().flex_none().child(line).children(problem))
    }
}

fn row((place, step): (usize, &Step)) -> Div {
    let color = if step.is_incomplete() {
        style::RED
    } else {
        style::TEXT
    };
    div()
        .py_1()
        .flex()
        .gap_3()
        .border_b_1()
        .border_color(rgb(style::LINE))
        .child(
            div()
                .flex_none()
                .w(px(28.))
                .text_color(rgb(style::MUTED))
                .child((place + 1).to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(rgb(color))
                .child(step.words()),
        )
}

fn help() -> Div {
    let lines = [
        "Walk, fight, talk to NPCs, take quests, travel and go through exits as always. The steps show up here while you play.",
        "The bot does not repeat your skills and every turn. It goes the same way, and fights with its own build and your team.",
        "Not recorded: the button \"Enter Mission\", hero flags, items you use, weapon sets, and what you carry in your hands. \
         Steps that you have to complete yourself are marked MISSING.",
        "The file has no names of characters in it, and nothing of the chat.",
    ];
    part()
        .child(heading("How it works"))
        .children(lines.map(small))
}
