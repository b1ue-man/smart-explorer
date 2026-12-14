package app.smartexplorer.android.screen

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** [hidesContent], [deleteTextEdit] and [ScreenControlService.enabledFromSettings] tests. */
class ScreenTextTargetTest {
    @Test
    fun screen_task_android_text_never_replaces_hidden_content() {
        val edit = "android.widget.EditText"
        // An ordinary field with or without text, and one showing its hint, take text.
        assertFalse(hidesContent(false, "abc", false, 3, edit))
        assertFalse(hidesContent(false, "", false, -1, edit))
        assertFalse(hidesContent(false, "Name", true, -1, edit))
        // A web or custom field that reports no text, no hint and no cursor says nothing about its content.
        assertTrue(hidesContent(false, null, false, -1, "android.view.View"))
        assertTrue(hidesContent(false, null, false, -1, edit))
        // A password field: empty (no text, no cursor) in the platform's family, with content masked.
        assertFalse(hidesContent(true, null, false, -1, edit))
        assertFalse(hidesContent(true, "Passwort", true, -1, edit))
        assertTrue(hidesContent(true, "•••", false, 3, edit))
        // A password field of a web or custom view without a cursor is no proof of an empty field.
        assertTrue(hidesContent(true, null, false, -1, "android.view.View"))
        assertTrue(hidesContent(true, null, false, -1, null))
    }

    @Test
    fun screen_task_android_delete_text_edit_handles_selection_surrogates_and_edges() {
        // Edge no-ops never throw or report errors.
        assertNull(deleteTextEdit("abc", 0, 0, forward = false))
        assertNull(deleteTextEdit("abc", 3, 3, forward = true))
        // Selection removal works for both Backspace and Delete.
        assertEquals("ac" to 1, deleteTextEdit("abc", 1, 2, forward = false))
        assertEquals("ac" to 1, deleteTextEdit("abc", 1, 2, forward = true))
        // Surrogate-pair emoji (UTF-16 length 2) is deleted as one code point.
        val emoji = "a\uD83D\uDE00b"
        assertEquals("ab" to 1, deleteTextEdit(emoji, 3, 3, forward = false))
        assertEquals("ab" to 1, deleteTextEdit(emoji, 1, 1, forward = true))
    }

    @Test
    fun screen_task_android_accessibility_enabled_requires_master_switch() {
        val pkg = "app.smartexplorer.android"
        val listed = "$pkg/${ScreenControlService::class.java.name}"
        assertTrue(ScreenControlService.enabledFromSettings(1, listed, pkg))
        assertFalse(ScreenControlService.enabledFromSettings(0, listed, pkg))
        assertFalse(ScreenControlService.enabledFromSettings(1, "other.pkg/.Service", pkg))
    }
}
