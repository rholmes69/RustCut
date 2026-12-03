//! File → Export character sheets…: copies the project's character sheets and reference
//! photos into a folder the user picks, named after each person.

use crate::app::EditorApp;
use crate::character_sheets;

pub fn export_dialog(app: &mut EditorApp) {
    let dir = app
        .project_path
        .as_ref()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()));
    let sheets = character_sheets::find(&app.project, dir.as_deref());
    if sheets.is_empty() {
        return app.notify_error(
            "No character sheets found: they come from the storyboard's cast, or images next to the project named like \"aishyla-character-sheet.png\" or \"aishyla-reference.png\"",
        );
    }
    let mut dlg = rfd::FileDialog::new().set_title(format!(
        "Folder for {} character sheet{}",
        sheets.len(),
        if sheets.len() == 1 { "" } else { "s" }
    ));
    if let Some(d) = &dir {
        dlg = dlg.set_directory(d);
    }
    let Some(out) = dlg.pick_folder() else { return };
    match character_sheets::export(&sheets, &out) {
        Ok(files) => {
            let names: Vec<String> = files
                .iter()
                .filter_map(|p| p.file_stem())
                .map(|s| s.to_string_lossy().into_owned())
                .collect();
            app.notify(format!(
                "Exported {}: {} → {}",
                files.len(),
                names.join(", "),
                out.display()
            ));
        }
        Err(e) => app.notify_error(format!("Export character sheets: {e:#}")),
    }
}
