package app.smartexplorer.android.ui.sync

import app.smartexplorer.android.api.ProjectApi
import app.smartexplorer.android.api.ProjectConflict
import app.smartexplorer.android.api.ProjectHubAnswer
import app.smartexplorer.android.api.ProjectStartReport
import app.smartexplorer.android.api.ProjectStatus
import app.smartexplorer.android.api.ProjectWorkState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Page „Projekte“ (plan C7 „Android“): the buttons per role and work state follow the desktop's
 * `projects_state::allowed` and the engine (R4-N-06), plus a hub in `submitting` that resumes only
 * an interrupted submit (R4-B-02, R42-B-02); the rule lines (R4-N-01) and the message after `start`
 * (R4-N-02).
 */
class ProjectSyncActionsTest {
    private val conflict = ProjectConflict(folder = "src", path = "a.txt", deviceId = "dev-b", deviceLabel = "B", detail = "beide geändert")

    private val phases = listOf(
        ProjectApi.PHASE_IDLE,
        ProjectApi.PHASE_ACTIVE,
        ProjectApi.PHASE_SUBMITTING,
        ProjectApi.PHASE_SUBMITTED,
        ProjectApi.PHASE_CONFLICTS,
    )

    private fun status(role: String, phase: String, conflicts: List<ProjectConflict> = listOf(conflict), interrupted: Boolean = false) =
        ProjectStatus(id = "p1", name = "Demo", role = role, state = ProjectWorkState(phase = phase), conflicts = conflicts, submitInterrupted = interrupted)

    private fun actions(start: Boolean = false, submit: Boolean = false, resolve: Boolean = false, edit: Boolean = false, add: Boolean = false, remove: Boolean = false) =
        ProjectActions(start = start, submit = submit, resolve = resolve, editSettings = edit, addMember = add, removeMember = remove)

    @Test
    fun project_sync_task_actions_per_role_and_state() {
        // Case for case as the desktop (`project_sync_task_desktop_order_actions_follow_work_state`,
        // `project_sync_task_desktop_settings_only_on_hub_outside_orders`): start and resolve without an
        // order, submit while it runs; in `submitting` submit only resumes an interrupted submit (R4-B-02)
        // and is not offered while another process still submits (R42-B-02); settings and new members
        // only on the hub and not while `active`/`submitting` freeze the work folders
        // (`WorkState::is_frozen`).
        fun hub(interrupted: Boolean) = mapOf(
            ProjectApi.PHASE_IDLE to actions(start = true, resolve = true, edit = true, add = true, remove = true),
            ProjectApi.PHASE_ACTIVE to actions(submit = true, remove = true),
            ProjectApi.PHASE_SUBMITTING to actions(submit = interrupted, remove = true),
            ProjectApi.PHASE_SUBMITTED to actions(edit = true, add = true, remove = true),
            ProjectApi.PHASE_CONFLICTS to actions(start = true, resolve = true, edit = true, add = true, remove = true),
        )
        // A member is never `submitting`, and only a hub's status view reports an interrupted submit:
        // were it shown, it may not submit again.
        val member = mapOf(
            ProjectApi.PHASE_IDLE to actions(start = true, resolve = true),
            ProjectApi.PHASE_ACTIVE to actions(submit = true),
            ProjectApi.PHASE_SUBMITTING to actions(),
            ProjectApi.PHASE_SUBMITTED to actions(),
            ProjectApi.PHASE_CONFLICTS to actions(start = true, resolve = true),
        )
        for (interrupted in listOf(false, true)) {
            for ((role, expected) in listOf(ProjectApi.ROLE_HUB to hub(interrupted), "member" to member)) {
                for (phase in phases) {
                    val got = actionsOf(status(role, phase, interrupted = interrupted), busy = false)
                    assertEquals("$role/$phase interrupted=$interrupted", expected.getValue(phase), got)
                }
            }
        }
    }

    @Test
    fun project_sync_task_actions_wait_for_a_running_action_and_a_listed_conflict() {
        for (role in listOf(ProjectApi.ROLE_HUB, "member")) {
            for (phase in phases) {
                assertEquals("$role/$phase busy", actions(), actionsOf(status(role, phase, interrupted = true), busy = true))
            }
            // Resolve only per listed conflict: none listed, none offered.
            for (phase in listOf(ProjectApi.PHASE_IDLE, ProjectApi.PHASE_CONFLICTS)) {
                assertFalse("$role/$phase no conflict", actionsOf(status(role, phase, conflicts = emptyList()), busy = false).resolve)
            }
        }
        // The conflicts of the `conflicts` phase count when the work file lists none.
        val fromPhase = ProjectStatus(role = "member", state = ProjectWorkState(phase = ProjectApi.PHASE_CONFLICTS, conflicts = listOf(conflict)))
        assertTrue(actionsOf(fromPhase, busy = false).resolve)
    }

    @Test
    fun project_sync_task_rule_lines_keep_leading_blanks() {
        // As desktop and engine (`trim_end`): ` #alt` is a pattern, ` !keep` no re-include.
        assertEquals(listOf(" #alt", " !keep", "build/", "#note"), ruleLines(" #alt\r\n !keep\nbuild/  \n\n   \n#note\t"))
        assertEquals(emptyList<String>(), ruleLines(""))
    }

    @Test
    fun project_sync_task_start_message_names_the_reread_hint() {
        val report = ProjectStartReport(
            notes = listOf("Hintergrunddienst läuft nicht"),
            hubAnswer = ProjectHubAnswer(orderSeq = 3, confirmed = false, cause = "Hauptgerät nicht erreichbar"),
            rereadHint = "Dateien, die vor `start` gelesen wurden, vor dem Ändern neu lesen.",
        )
        assertEquals(
            listOf("Hintergrunddienst läuft nicht", "Hauptgerät nicht erreichbar", "Dateien, die vor `start` gelesen wurden, vor dem Ändern neu lesen."),
            startNotes(report),
        )
        assertEquals(listOf("Neu lesen."), startNotes(ProjectStartReport(rereadHint = "Neu lesen.")))
        assertEquals(emptyList<String>(), startNotes(ProjectStartReport()))
        assertEquals(emptyList<String>(), startNotes(null))
    }
}
