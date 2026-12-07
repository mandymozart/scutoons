//! A file dropped on the window. On a Scene layer's picture row in the Inspector it is that layer's picture: refused
//! there unless its name says picture, uploaded, found again as a registered picture at the path the server returned,
//! and filled only while the layer is still the one it was dropped on. Anywhere else it is uploaded to the open item's
//! folder (library.rs).
use crate::scene::{Field, SceneView};
use crate::Hit;
use deck_catalog::library::{family::version_name, Kind};
use deck_space::scene_edit::Part;
use std::path::Path;

/// The layer a dropped file is meant for: the opening of the Scene, its document as it stood and the layer's index. A
/// change of the document, another opening, a member opened as its rig or Play lets it go; a plain selection does not.
pub(crate) struct DropTarget {
    opened: u64,
    doc: u64,
    pub layer: usize,
}

impl DropTarget {
    pub(crate) fn capture(view: &SceneView, layer: usize) -> Option<Self> {
        view.edit.doc.stage.layers.get(layer)?;
        Some(Self { opened: view.opened, doc: crate::autosave::fingerprint(&view.edit.doc), layer })
    }

    pub(crate) fn holds(&self, view: &SceneView) -> bool {
        view.opened == self.opened && view.inside.is_none() && crate::autosave::fingerprint(&view.edit.doc) == self.doc
    }
}

/// The story shot a dropped file's upload is for (#1184): its picture slot fills once the Library has the file, while the
/// chapter is still open and the shot still picked.
pub(crate) struct ShotDrop {
    chapter: deck_ui::story_editor::ChapterKey,
    key: deck_ui::story_editor::ShotKey,
}

impl crate::App {
    /// Where a file was let go: the OS pointer in the window (Windows hands no point with the drop). Unknown: off the
    /// window – the pointer from before the drag says nothing about where it ended.
    pub(crate) fn drop_point(&self) -> (f32, f32) {
        let s = self.scale();
        self.window.as_deref().and_then(os_pointer).map_or((f32::NAN, f32::NAN), |(x, y)| (x as f32 / s, y as f32 / s))
    }

    /// the layer whose picture row in the Inspector is at `at`, while a Scene is edited and nothing lies over it
    fn picture_row_at(&self, at: (f32, f32)) -> Option<usize> {
        if self.library.picking() || self.menu.is_some() || self.main_menu.is_some() || self.tools.menu_open() {
            return None;
        }
        let view = self.scene.as_ref().filter(|v| v.inside.is_none())?;
        let Part::Layer(l) = view.sel else { return None };
        let on = self.panel.hits.iter().any(|(r, h)| *h == Hit::SceneField(Field::Picture) && r.has(at.0, at.1));
        (on && self.workspace == crate::show::Workspace::Stage).then_some(l)
    }

    /// the picked story shot whose picture row in the Story Inspector is at `at` (#1184)
    fn shot_picture_at(&self, at: (f32, f32)) -> Option<ShotDrop> {
        if self.workspace != crate::show::Workspace::Story || self.library.picking() || self.menu.is_some() || self.main_menu.is_some() {
            return None;
        }
        let on = deck_ui::story_editor::inspector_hit(&self.story_editor.controls.inspector, at.0, at.1);
        if on != Some(deck_ui::story_editor::InspectorPress::PictureRow) {
            return None;
        }
        let story = &self.story_editor.story;
        Some(ShotDrop { chapter: story.chapter_key()?, key: story.shot_inspector()?.key })
    }

    /// The window's dropped file at `at`.
    pub(crate) fn file_dropped(&mut self, file: &Path, at: (f32, f32)) {
        if let Some(target) = self.shot_picture_at(at) {
            let name = file.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            let kind = version_name(name).kind;
            let why = if !matches!(kind, Kind::Image | Kind::Video) {
                Some(format!("A shot's picture is a picture or a clip. {name} is {}.", kind.word()))
            } else if self.auth.token().is_none() {
                Some("sign in to add files".to_string())
            } else if self.library.upload_pending() {
                Some("one upload at a time: the last one is still on its way".to_string())
            } else {
                None
            };
            if let Some(why) = why {
                return self.refuse(why, at.0, at.1);
            }
            return match self.library.upload(file) {
                Ok(path) => {
                    tracing::debug!("file drop on shot {}'s picture: uploading to {path}", target.key.shot);
                    self.shot_drop = Some(target);
                    self.note(format!("uploading to {path}"));
                }
                Err(why) => self.refuse(why, at.0, at.1),
            };
        }
        let Some(layer) = self.picture_row_at(at) else { return self.library_file(file) };
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        if let Some(why) = row_refusal(self.play.playing(), name, self.auth.token().is_some(), self.library.upload_pending()) {
            tracing::debug!("file drop on layer {} refused: {why}", layer + 1);
            return self.refuse(why, at.0, at.1);
        }
        let Some(target) = self.scene.as_ref().and_then(|v| DropTarget::capture(v, layer)) else { return };
        match self.library.upload(file) {
            Ok(path) => {
                tracing::debug!("file drop on layer {}: uploading to {path}", layer + 1);
                self.layer_drop = Some(target);
                self.note(format!("uploading to {path}"));
            }
            Err(why) => self.refuse(why, at.0, at.1),
        }
    }

    /// Each frame: a dropped file's layer let go when it is no longer the one it was dropped on; the returned path
    /// filled once the Library has it as a picture, else refused at the slot.
    pub(crate) fn follow_file_drop(&mut self) {
        if self.shot_drop.is_some() {
            return self.follow_shot_drop();
        }
        let landed = self.library.take_landed();
        let Some(target) = self.layer_drop.as_ref() else { return };
        let held = !self.play.playing() && self.workspace == crate::show::Workspace::Stage && self.scene.as_ref().is_some_and(|v| target.holds(v));
        if !held {
            tracing::debug!("file drop on layer {}: the target left, nothing fills", target.layer + 1);
            self.layer_drop = None;
            return;
        }
        let layer = target.layer;
        let done = match landed {
            None if self.library.upload_pending() => return,
            None => Err("the upload ended without a file".to_string()),
            Some(r) => r.and_then(|path| self.library.registered_picture(&path)),
        };
        self.layer_drop = None;
        match done {
            Ok(path) => {
                tracing::debug!("file drop on layer {}: fills {path}", layer + 1);
                self.scene_layer(layer, &path);
            }
            Err(why) => {
                tracing::debug!("file drop on layer {} refused: {why}", layer + 1);
                let at = self.panel.hits.iter().find(|(_, h)| *h == Hit::SceneField(Field::Picture)).map_or(self.cursor, |(r, _)| (r.x + r.w * 0.5, r.y + r.h * 0.5));
                self.refuse(why, at.0, at.1);
            }
        }
    }
}

impl crate::App {
    /// Each frame while a shot's upload is on its way: the shot let go when its chapter closed or another shot is
    /// picked; else the returned path fills the shot's picture slot through the core (`use_file`), as a Library pick
    /// does.
    fn follow_shot_drop(&mut self) {
        let landed = self.library.take_landed();
        let Some(target) = self.shot_drop.as_ref() else { return };
        let story = &self.story_editor.story;
        if story.chapter_key().as_ref() != Some(&target.chapter) || story.shot_key() != Some(&target.key) {
            tracing::debug!("file drop on shot {}: the shot left, nothing fills", target.key.shot);
            self.shot_drop = None;
            return;
        }
        let done = match landed {
            None if self.library.upload_pending() => return,
            None => Err("the upload ended without a file".to_string()),
            Some(r) => r,
        };
        let Some(target) = self.shot_drop.take() else { return };
        let filled = done.and_then(|path| {
            let kind = version_name(&path).kind;
            let address = if kind == Kind::Video { format!("video:{path}") } else { format!("image:{path}") };
            self.story_slot_file(&target.key, &address)
        });
        if let Err(why) = filled {
            tracing::debug!("file drop on shot {} refused: {why}", target.key.shot);
            self.refuse(why, self.cursor.0, self.cursor.1);
        }
    }
}

/// Why a file dropped on a layer's picture row starts no upload: Play (it would only be dropped on Stop), a name that is
/// no picture, nobody signed in, an upload still on its way.
fn row_refusal(playing: bool, name: &str, signed_in: bool, pending: bool) -> Option<String> {
    let kind = version_name(name).kind;
    if playing {
        Some("stop the scene before dropping a file on a layer".to_string())
    } else if kind != Kind::Image {
        Some(format!("The layer needs a picture. {name} is {}.", kind.word()))
    } else if !signed_in {
        Some("sign in to add files".to_string())
    } else if pending {
        Some("one upload at a time: the last one is still on its way".to_string())
    } else {
        None
    }
}

#[cfg(windows)]
fn os_pointer(w: &winit::window::Window) -> Option<(f64, f64)> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let RawWindowHandle::Win32(h) = w.window_handle().ok()?.as_raw() else { return None };
    let mut p = POINT { x: 0, y: 0 };
    // SAFETY: both calls only write the point; the handle is this window's, alive while `w` is
    let ok = unsafe { GetCursorPos(&mut p) != 0 && ScreenToClient(h.hwnd.get(), &mut p) != 0 };
    ok.then_some((f64::from(p.x), f64::from(p.y)))
}

#[cfg(not(windows))]
fn os_pointer(_: &winit::window::Window) -> Option<(f64, f64)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::show::build::SceneOpen;
    use deck_space::scene_document::SceneDocument;

    fn open() -> SceneView {
        let mut doc = SceneDocument::new("duet", "Duet", vec!["catpope".into()]);
        doc.recast(&["character:catpope".into()]);
        let (mut view, _, _) = SceneView::open(SceneOpen { doc, base: Some(3), kept: None, note: None, save: None }, None).unwrap();
        view.edit.add_stack().unwrap();
        view
    }

    #[test]
    fn a_file_on_a_picture_row_in_play_is_refused_before_anything_else() {
        assert!(row_refusal(true, "sky.png", true, false).is_some_and(|w| w.contains("stop the scene")), "Play: no upload, even for a picture");
        assert!(row_refusal(true, "tone.wav", false, true).is_some_and(|w| w.contains("stop the scene")));
        assert!(row_refusal(false, "tone.wav", true, false).is_some_and(|w| w.contains("audio")));
        assert!(row_refusal(false, "sky.png", false, false).is_some_and(|w| w.contains("sign in")));
        assert!(row_refusal(false, "sky.png", true, true).is_some_and(|w| w.contains("one upload")));
        assert_eq!(row_refusal(false, "Sky.PNG", true, false), None);
    }

    #[test]
    fn a_drop_target_survives_a_selection_but_not_an_edit_a_removal_or_another_opening() {
        let mut view = open();
        view.sel = Part::Layer(1);
        let target = DropTarget::capture(&view, 1).unwrap();
        view.sel = Part::Layer(0);
        assert!(target.holds(&view), "a plain selection keeps the layer");
        let mut reopened = open();
        reopened.sel = Part::Layer(1);
        assert!(!target.holds(&reopened), "the same document opened again is another view");
        view.edit.move_layer(2, 9.0).unwrap();
        assert!(!target.holds(&view), "an edit elsewhere in the document lets it go");
        let mut view = open();
        let target = DropTarget::capture(&view, 1).unwrap();
        view.edit.remove_layer(0).unwrap();
        assert!(!target.holds(&view), "a removal lets it go even though index 1 still names a layer");
        assert!(DropTarget::capture(&view, 9).is_none());
    }
}
