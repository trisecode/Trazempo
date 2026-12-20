//! The main thread only presents complete frames. Editing pauses playback;
//! export owns a separate montage snapshot and never follows later edits.
use super::super::{movie::Movie, play::Playback};
use super::{Controller, MOVIE, PLAY, SequenceView};
use objc2::msg_send;
use objc2_app_kit::{NSControl, NSWindow};
use objc2_foundation::{NSDate, NSString};
use trazempo_viewer::RenderResult;

#[derive(Default)]
pub(super) struct Transport {
    play: Option<Playback>,
    movie: Option<Movie>,
    last_progress: Option<u64>,
}

fn title(button: &NSControl, text: &str) {
    // Both controls are NSButtons returned by native::button.
    unsafe {
        let _: () = msg_send![button, setTitle: &*NSString::from_str(text)];
    }
}

impl Transport {
    pub(super) fn deadline(&self) -> objc2::rc::Retained<NSDate> {
        if self.play.is_some() {
            NSDate::dateWithTimeIntervalSinceNow(0.001)
        } else if self.movie.is_some() {
            NSDate::dateWithTimeIntervalSinceNow(0.08)
        } else {
            NSDate::distantFuture()
        }
    }

    fn pause(&mut self, view: &SequenceView) -> bool {
        if self.play.take().is_none() {
            return false;
        }
        title(&view.ui().play, "Play");
        view.ui().feedback("Paused.", false);
        true
    }

    pub(super) fn command(
        &mut self,
        view: &SequenceView,
        window: &NSWindow,
        session: &mut Controller,
        command: isize,
    ) -> RenderResult<()> {
        let ui = view.ui();
        let playing = self.pause(view);
        match command {
            PLAY if !playing && self.movie.is_none() => {
                if session.global + 1 == session.sequence().clock().frame_count() {
                    session.seek(0);
                }
                view.refresh(session, false, false);
                if !ui.preview_error.isHidden() {
                    return Err("Cannot play: preview unavailable.".into());
                }
                self.play = Some(Playback::start(
                    session.root(),
                    session.sequence(),
                    session.global,
                )?);
                title(&ui.play, "Pause");
                ui.feedback("Playing sequence.", false);
            }
            PLAY => (),
            MOVIE => {
                if let Some(movie) = &mut self.movie {
                    movie.cancel();
                    ui.movie.setEnabled(false);
                    ui.feedback("Canceling export…", false);
                } else {
                    self.movie = Some(Movie::start(session.root(), session.sequence())?);
                    self.last_progress = None;
                    title(&ui.movie, "Cancel Export");
                    ui.play.setEnabled(false);
                    ui.feedback("Preparing movie…", false);
                }
            }
            _ => view.command(window, session, command)?,
        }
        Ok(())
    }

    pub(super) fn update(&mut self, view: &SequenceView, session: &mut Controller) {
        let ui = view.ui();
        if let Some(player) = &mut self.play {
            let result = player.poll().and_then(|next| {
                if let Some((index, rgba)) = next {
                    ui.preview.present(&rgba)?;
                    session.seek(index);
                    view.position(session);
                }
                Ok(())
            });
            if let Err(error) = result {
                self.pause(view);
                ui.feedback(&format!("Playback stopped: {error}"), true);
            } else if player.finished() {
                self.pause(view);
                ui.feedback("End of sequence.", false);
            }
        }
        if let Some(movie) = &mut self.movie {
            let progress = movie.progress();
            if let Some(result) = movie.poll() {
                self.movie = None;
                title(&ui.movie, "Export MP4");
                ui.movie.setEnabled(true);
                ui.play.setEnabled(true);
                match result {
                    Ok(path) => ui.feedback(&format!("Exported: {}", path.display()), false),
                    Err(error) => ui.feedback(&format!("Export stopped: {error}"), true),
                }
            } else if self.last_progress != Some(progress) && ui.movie.isEnabled() {
                self.last_progress = Some(progress);
                ui.feedback(&format!("Exporting snapshot · {progress} frames"), false);
            }
        }
    }
}
