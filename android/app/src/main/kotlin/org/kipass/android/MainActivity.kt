package org.kipass.android

import android.app.Activity
import android.os.Build
import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import android.content.Intent
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.activity.result.contract.ActivityResultContracts.OpenDocumentTree
import androidx.activity.enableEdgeToEdge
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.ui.res.stringResource

/** No screenshots, no picture in the list of recent apps, no windows of other apps on top. Debug builds only ever open test databases. */
fun Activity.protectScreen() {
    if (Build.VERSION.SDK_INT >= 31) window.setHideOverlayWindows(true)
    if (!BuildConfig.DEBUG) window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
}

class MainActivity : ComponentActivity() {
    override fun onUserInteraction() = model.onTouched()

    /** Here and not in a screen: the app can lock itself while the picker is open. */
    val pickDatabase = registerForActivityResult(OpenDocument()) { it?.let(model::choose) }

    /** The folder for backup copies; kept here because the app may lock while the system picker is open. */
    val pickBackupFolder = registerForActivityResult(OpenDocumentTree()) { uri ->
        if (uri == null) return@registerForActivityResult
        contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
        model.settings.backupFolder = uri.toString()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        protectScreen()
        setContent {
            KiPassTheme {
                Surface(color = MaterialTheme.colorScheme.surfaceContainer) {
                    val root = model.root
                    if (root == null) {
                        LockedScreen(model)
                    } else if (model.offerPin) {
                        NewPinScreen(model, R.string.not_now, onDismiss = { model.offerPin = false; model.settings.pinDeclined = true })
                    } else {
                        AnimatedContent(
                            if (model.settingsOpen) model.settings else model.edit ?: model.entry,
                            transitionSpec = {
                                val side = if (targetState != null) 1 else -1
                                (slideInHorizontally { side * it / 6 } + fadeIn()) togetherWith (slideOutHorizontally { -side * it / 6 } + fadeOut())
                            },
                            contentKey = { if (it is Entry) it.id else if (it is Edit) "edit" else it },
                            label = "screen",
                        ) { shown ->
                            when (shown) {
                                is Settings -> SettingsScreen(model)
                                is Edit -> EditScreen(model, shown)
                                is Entry -> {
                                    BackHandler { model.entry = null }
                                    EntryScreen(model, shown, onBack = { model.entry = null })
                                }
                                else -> ListScreen(model, root)
                            }
                        }
                        if (model.waiting != null) AlertDialog(
                            { model.waiting = null },
                            { TextButton({ pickDatabase.launch(arrayOf("*/*")) }) { Text(stringResource(R.string.choose_file)) } },
                            dismissButton = { TextButton({ model.waiting = null }) { Text(stringResource(R.string.cancel)) } },
                            title = { Text(stringResource(R.string.allow_writing)) },
                            text = { Text(stringResource(R.string.allow_writing_text, model.databaseName.orEmpty())) },
                        )
                    }
                    model.agentsCreated?.let { (code, file) -> AgentsDialog(code, file) { model.agentsCreated = null } }
                }
            }
        }
    }
}

/** The code is also the password of the new database and is shown only here. */
@Composable
private fun AgentsDialog(code: String, file: String, close: () -> Unit) {
    val context = LocalContext.current
    AlertDialog(
        close,
        { TextButton({ copySecret(context, code) }) { Text(stringResource(R.string.copy_code)) } },
        dismissButton = { TextButton(close) { Text(stringResource(R.string.close)) } },
        title = { Text(stringResource(R.string.agents_created)) },
        text = {
            SelectionContainer {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text(stringResource(R.string.agents_code), style = MaterialTheme.typography.labelLarge)
                    Text(code, style = MaterialTheme.typography.titleMedium, fontFamily = FontFamily.Monospace)
                    Text(stringResource(R.string.agents_give))
                    Text("kipass-agent setup $file", fontFamily = FontFamily.Monospace)
                    Text(stringResource(R.string.agents_note))
                }
            }
        },
    )
}
