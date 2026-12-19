package dev.gecode.iris

import com.intellij.notification.Notification
import com.intellij.notification.NotificationAction
import com.intellij.notification.NotificationGroupManager
import com.intellij.notification.NotificationType
import com.intellij.openapi.components.Service
import com.intellij.openapi.options.ShowSettingsUtil
import com.intellij.openapi.progress.ProgressIndicator
import com.intellij.openapi.progress.Task
import com.intellij.openapi.project.Project
import com.intellij.openapi.util.text.StringUtil
import com.intellij.platform.lsp.api.LspServerManager
import java.util.concurrent.atomic.AtomicBoolean

@Service(Service.Level.PROJECT)
class IrisLspNotifications(private val project: Project) {
    private var missingExecutable: Notification? = null
    private var otherLanguage: Notification? = null
    private val downloading = AtomicBoolean()

    @Synchronized
    internal fun showMissingExecutable(release: IrisBinaryDownload? = null) {
        if (missingExecutable?.isExpired == false) return
        val offer = when {
            release == null -> ""
            release.target == null -> "<br>No Iris release is available for ${release.os} (${release.arch}). Use a manual installation."
            !release.releaseReadsIrisLanguage ->
                "<br>No download is offered: the iris ${release.version} release reads only Iris 0.1, not Iris $IRIS_LANGUAGE."
            else -> "<br>Download iris ${release.version}, which reads Iris $IRIS_LANGUAGE, for ${release.target} " +
                "from ${release.releaseUrl}? " +
                "The IDE reports the transfer size during download. No files are downloaded until you accept."
        }
        val notification = notificationGroup()
            .createNotification(
                "Iris executable not found",
                "This plugin needs an iris that reads Iris $IRIS_LANGUAGE. " + INSTALL_INSTRUCTIONS +
                    " Check that a configured file is executable." + offer,
                NotificationType.WARNING,
            ).addAction(configureAction())
        if (release?.target != null && release.releaseReadsIrisLanguage) {
            notification.addAction(NotificationAction.createSimple("Download iris ${release.version}") { installServer(release) })
            // Keep the warning and manual-install instructions available after declining.
            notification.addAction(NotificationAction.createSimple("Not now") { notification.hideBalloon() })
        }
        missingExecutable = notification
        notification.notify(project)
    }

    /** Warns that [executable], which printed [version] for `--version`, does not read [IRIS_LANGUAGE]. */
    @Synchronized
    internal fun showOtherLanguage(executable: String, version: String?) {
        if (otherLanguage?.isExpired == false) return
        val reported = version?.let { "reports <code>${StringUtil.escapeXmlEntities(it)}</code>" }
            ?: "did not answer <code>--version</code>"
        val notification = notificationGroup().createNotification(
            "Iris executable does not read Iris $IRIS_LANGUAGE",
            "<code>${StringUtil.escapeXmlEntities(executable)}</code> $reported. This plugin highlights Iris " +
                "$IRIS_LANGUAGE and starts an iris only when its version lists language $IRIS_LANGUAGE. " +
                INSTALL_INSTRUCTIONS,
            NotificationType.WARNING,
        ).addAction(configureAction())
        otherLanguage = notification
        notification.notify(project)
    }

    private fun configureAction() = NotificationAction.createSimple("Configure Iris") {
        ShowSettingsUtil.getInstance().showSettingsDialog(project, IrisLspConfigurable::class.java)
    }

    private fun installServer(release: IrisBinaryDownload) {
        if (!downloading.compareAndSet(false, true)) return
        object : Task.Backgroundable(project, "Download iris ${release.version}", true) {
            override fun run(indicator: ProgressIndicator) { release.install(indicator) }

            override fun onSuccess() {
                if (project.isDisposed) return
                clear()
                LspServerManager.getInstance(project).stopAndRestartIfNeeded(IrisLspSupportProvider::class.java)
            }

            override fun onThrowable(error: Throwable) {
                if (project.isDisposed) return
                notificationGroup().createNotification(
                    "Iris download failed",
                    StringUtil.escapeXmlEntities(error.message ?: error.javaClass.simpleName) +
                        " Retry from the Iris executable not found notification, or configure a manually installed binary.",
                    NotificationType.ERROR,
                ).notify(project)
            }

            override fun onFinished() { downloading.set(false) }
        }.queue()
    }

    private fun notificationGroup() = NotificationGroupManager.getInstance().getNotificationGroup("Iris language server")

    @Synchronized
    fun clear() {
        missingExecutable?.expire()
        missingExecutable = null
        otherLanguage?.expire()
        otherLanguage = null
    }

    private companion object {
        const val INSTALL_INSTRUCTIONS =
            "Install iris by building from the Iris repository: in rust/, run " +
                "<code>cargo build --locked -p gecode-iris-cli --bin iris</code>. " +
                "In Settings → Languages &amp; Frameworks → Iris, set Executable path to " +
                "rust/target/debug/iris (iris.exe on Windows), or put iris on PATH and leave the field empty. " +
                "Then run Restart Iris Language Server."
    }
}
